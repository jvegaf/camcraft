#!/usr/bin/env bash
# Fails when a `path:line` citation in the documentation names a file the tree does not have or a line
# the file does not reach.
#
# The pages cite their sources with `path:line` so a reader can go and see the code; nothing checked
# those numbers, so they drift silently when the code moves and the sentence keeps its authority. This
# gate checks the part that can be checked mechanically: the cited path resolves to a file of this
# repository and the cited line — or every line of a cited range — exists inside it. `N >= 1`, `M >= N`
# and `M <=` the file's line count. That is all.
#
# It is deliberately NOT a claim that the cited line says what the sentence says. That needs content
# anchors the documentation does not carry, and a checker that reports "49 citations verified" without
# having read one of them would be worse than no checker at all. A citation that points at a real line
# of a real file passes here even if the line moved; the truth of the sentence is still a person's job.
# The final success line says so out loud.
#
# `--symbols` measures a part of that second half, and only measures it. The pages very often name the
# identifier beside the number — `` `open_document` (`lib.rs:1083`) `` — and that name can be looked for
# in the cited line. With the flag, every verified citation is classified as `matched` (the cited line
# contains the identifier), `not-in-line` (the page named one and the line does not carry it) or
# `no-symbol` (no identifier sits beside the number); the three counts print after the usual summary,
# and up to 20 `not-in-line` citations print under them, as `symbol-miss  <page>:<line>  <symbol> →
# <cited path>:<line>`, so a person can judge them. It exits 0 whatever it finds: it is a measurement of
# what a symbol check would buy and cost, not a gate, and its line says so. `--symbols-strict` runs the
# same pass as a defect and exits 1 on a miss: it is the gate, wired into `scripts/check.sh` and into
# both cheap jobs of `.github/workflows/ci.yml`. Without either flag none of this runs.
#
# What counts as the identifier beside a number — the shapes the pages actually write, read off `docs/`
# instead of guessed: `` `ident` (`path:N`) ``, `` (`ident`, `path:N`) `` and the table row
# `` | `ident` | `path:N` | ``, all of which put the name and the number in one claim. So the symbol is
# the code span immediately before the citation on the same line, joined to it by nothing except that
# punctuation: `(`, `,`, `|`, `en` (the Spanish pages write "`checksum` en `:1123`") or a lone space
# where the page wraps both in one paren group. Anything else between them — prose, a full stop, another
# clause — means the page did not name the identifier *beside this number*, and the citation is
# `no-symbol`. The span must also look like an identifier, `snake_case`, `CamelCase` or `Type::method`,
# so a path, a crate name in kebab-case (`cam-units`), a flag, a message shape or call syntax
# (`effective_name()`) is not compared: those are the page's words, not its claim about the line. A span
# of one character (`X`, `Y`) is not one of those names either: it is an axis label or a table cell, and
# a line carrying the letter says nothing about the claim.
#
# Two more shapes put a name and a number next to each other without pairing them, and the pass skips
# them as `no-symbol` instead of reporting a miss it cannot justify. Neither is a guess about content;
# both are the page's own layout:
#   * a name the page listed in a run beside a run of numbers. A page that enumerates names and then
#     numbers — `` `alpha_name`, `beta_name` (`path:436`, `:471`, `:485`) `` — pairs them by order, so
#     the name beside the first number belongs to another one of the list and is not a claim about that
#     line. The run is counted over the spans the page joins with a list separator (`,`, `/` and the
#     Spanish `y`, `e`, `ni`), and it carries across a line break when the page wrapped the list and the
#     line above ends inside it.
#   * a name that is the cited file's own name, `ViewportHud` beside `ViewportHud.svelte`: the page is
#     pointing at the file, which is named after the component, and its body has no reason to write the
#     word again.
# What the pass still cannot separate from a claim is the prose mention and the table cell whose name
# belongs to another column: `M48` in a description cell cites nothing, and `Path` over a list of entry
# points is a sentence about a list of files, but both sit beside their number exactly as a claim does.
# Six `matched` citations in this tree are that same shape, so skipping them would silence real matches
# instead of fixing the pairing: they stay in `not-in-line`, where a person reads them.
#
# Two readings keep the measure from lying about what it compared. A range is read whole: the name may
# sit on any line of the span, because a page cites a span of an impl block or a struct and the member is
# rarely on its first line. A qualified name is looked for as written *and* by its last `::` segment,
# because the pages qualify a member with the type it lives in (`Failure::input`, `Document::validate`)
# while the line writes only the member (`pub fn input`, `pub fn validate`). What remains naive is a
# citation at the call site of a symbol defined elsewhere and a page that names a symbol and cites a
# different file for context: both land in `not-in-line`. Those are the ones the page has to speak for:
# a line carrying the narrow marker below leaves the comparison out, and what is left is the strict
# gate's business.
#
# What counts as a citation — and every one of them is counted, in one of the classes the summary names:
#   * an inline code span whose whole content is `path:items`, where `items` is one line (`1180`), one
#     range (`1180-1194`) or a comma-separated list of those (`45,139,170`). Every number of a list is
#     its own citation, so a list of five is five citations, each checked on its own.
#   * the upper end of an en-dash range written as two spans, `` `document.rs:29`–`33` ``: the plain
#     number belongs to the citation on its left and is checked against the same file, as one range.
#     Only the typographic dashes (en `–` and em `—`) join two spans. An ASCII hyphen does not: `-`
#     after a citation is punctuation or an arithmetic dash far more often than a range, and the plain
#     number that follows one (a year, a count) is not a line the page claimed. Left unjoined, the
#     citation keeps its own number and nothing is read as a range that ends at that number.
#   * a bare `:items` span attaches to the file named by the nearest preceding `path:items` citation
#     **on the same line**. A bare citation with no such anchor on its line is `unattributable`: printed
#     on stdout and counted as skipped, never as a defect, because the gate cannot see which file it
#     means. A bare citation whose anchor is not a claim about this repository — an absolute path, a URL,
#     a name that matches no tracked file — is `unanchored`: printed and counted the same way, because
#     the file it continues is not one this gate can read. A continuation of a `missing` file is
#     `unanchored` too: the full `path:N` is the one defect that file costs, and the `:N` after it is
#     reported as belonging to that anchor instead of reading as a second, unrelated error.
#
# A path resolves to the one tracked file whose path ends with it, because the docs cite a crate from
# the crate's own root (`cam-store/src/document.rs`) while the file lives under `src-tauri/crates/`.
# A name with no directory that also exists at the repository root means that root file: the docs write
# the root manifest bare (`Cargo.toml`, `justfile`, `package.json`) and a nested one with its
# directory (`src-tauri/Cargo.toml`). Two names the gate will not guess about:
#   * a name that ends two or more tracked files and is not a root file (`lib.rs`, `document.rs`)
#     names none of them in particular: printed as `ambiguous` and counted as skipped, so the shape
#     cannot hide a typo.
#   * a name with no directory that ends no tracked file (`camlib.py:8504`, `cut_fractions:152`) is not
#     a citation of this tree and is not read. A path that carries a directory and matches nothing is a
#     `missing` defect instead.
#
# Not every page is a claim about the tree as it is. `odd/**` (task records) and `docs/old/**`
# (retired documentation) describe the tree as it was when they were written: a citation there was
# true then, and re-anchoring it to today's files would falsify the record instead of fixing it. So
# those pages are not judged, and they are counted in the summary — `N excluded` — so that
# `citations ok` is never read as "every citation in the repository was checked". Everything else
# stays in scope: root-level markdown and `docs/**` outside `docs/old/**`.
#
# The escape hatch is the one `scripts/check-docs.sh` uses: a line carrying `docs-check: ignore` is a
# line that quotes a citation on purpose, and it is not read. Two markers live in this family and they
# are not the same size. `docs-check: ignore` is the wide one: the line is not read at all, so nothing
# on it is a citation and nothing about it is checked. `citations-check: no-symbol` is the narrow one,
# and it speaks only to the symbol pass: the line's citations are still read, still checked for their
# file and for their line and range, and still fail when they point past EOF — only the identifier the
# pass found beside the number is not judged, and it is counted `no-symbol` instead of being compared.
# It is the page's own statement that its number is right and the pairing is not knowable: a name
# printed in a sentence, or in a table cell, that sits beside a number the page cites for something
# else. Without `--symbols` or `--symbols-strict` nothing reads it, because the gate judges no symbol.
# Fenced code blocks are examples too, so nothing inside ``` or ~~~ is read either. Only tracked `.md`
# files are read, from the repository root, standard library only, so CI needs no toolchain.
#
# Output follows `scripts/check-gaps-states.sh`: one defect per line on stderr as `<rule>  <where>
# <detail>` (the rule is `missing` or `line`, the where is `<file>:<line>` of the page), ordered by
# page and then by line. The count in the summary is the number of lines printed: a citation repeated
# on one line is one line and one defect. Skips print on stdout as `unattributable  <where>: <span>`
# and `ambiguous  <where>: <span>`. With no defect it prints
# `citations ok: <v> verified, <s> skipped (<b> bare with no anchor, <a> ambiguous, <u> unanchored),
# <f> file(s) judged, <x> excluded (odd/, docs/old/) — paths and line numbers only, not what the lines
# say`
# and exits 0. Every citation-shaped span on a judged page lands in exactly one of those classes:
# verified, skipped (`unattributable`, `ambiguous` or `unanchored`) or a defect.
set -euo pipefail
cd "$(dirname "$0")/.."

python3 - "$@" <<'PY'
import re
import subprocess
import sys
from pathlib import Path, PurePosixPath

MEASURE = "--symbols"
STRICT_FLAG = "--symbols-strict"
ARGS = sys.argv[1:]
UNKNOWN = [arg for arg in ARGS if arg not in (MEASURE, STRICT_FLAG)]
if UNKNOWN:
    # A gate with a flag that fails the tree must not swallow a typo of it: `--symbol-strict` would
    # otherwise run the plain gate and pass. Two verdicts are the gate's (0 and 1); a bad argument is a
    # third exit that never means "citations are fine".
    print(f"check-citations: unknown argument `{UNKNOWN[0]}`\n"
          f"usage: scripts/check-citations.sh [{MEASURE} | {STRICT_FLAG}]", file=sys.stderr)
    sys.exit(2)
SYMBOLS = MEASURE in ARGS or STRICT_FLAG in ARGS
STRICT = STRICT_FLAG in ARGS

ROOT = Path.cwd()
SPAN = re.compile(r"`([^`\n]*)`")
FENCE = re.compile(r"^(`{3,}|~{3,})")
# One number or one `N-M` range; a citation carries one or a comma-separated list of them.
ITEM = r"\d+(?:-\d+)?"
FULL = re.compile(rf"^(\S+?):({ITEM}(?:,{ITEM})*)$")
BARE = re.compile(rf"^:({ITEM}(?:,{ITEM})*)$")
# The upper end of an en-dash range is a plain number in its own span.
UPPER = re.compile(r"^\d+$")
# The typographic dashes only: an ASCII `-` between two spans is punctuation or arithmetic far more
# often than a range, and the number after it is nobody's cited line. See the header.
DASHES = ("–", "—")
# `https:`, `mailto:`, `C:` — anything with a scheme is not a path of this repository.
SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.\-]*:")
# The same marker `check-docs.sh` honours, because it is the same kind of example to quote.
SKIP_MARKER = "docs-check: ignore"
# The narrow marker: the page says its number is right and the name beside it is not a claim about that
# line. It speaks only to the symbol pass — existence and the range are still checked — and only when
# one of the two flags asks for that pass. See the header.
NO_SYMBOL_MARKER = "citations-check: no-symbol"
# Pages that describe the tree as it was, not as it is. See the header: they are counted, never judged.
HISTORICAL = ("odd/", "docs/old/")
# The forms a page names an identifier in: `snake_case`, `CamelCase` and `Type::method`. Everything else
# a page sets in code style — a path, a kebab-case crate, a flag, a message shape — is prose here. A span
# of one character is not an identifier: it is an axis label or a table cell. See the header.
SYMBOL = re.compile(
    r"^(?:[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z][A-Za-z0-9_]*)+"
    r"|[A-Z][A-Za-z0-9]+"
    r"|[a-z][a-z0-9]*(?:_[a-z0-9]+)+)$")
# What may sit between the name and the number that cites it, once the spaces and the parentheses of the
# group are stripped: ` (`, `, `, ` | ` (and `) | ` at a table cell's end) and ` en `. See the header.
JOINS = frozenset({"", ",", "|", "en"})
# The separators a page joins the members of a list with, once the spaces and the parentheses of the
# group are stripped: `a`, `b` and `a` / `b`, and the Spanish `a`, `b` y `c`, `a`, `b` e `c`, `a` ni `b`.
LIST_JOINS = frozenset({",", "/", "ni", "y", "e"})


def tracked(patterns):
    return [name for name in subprocess.run(
        ["git", "ls-files", "-z", *patterns], capture_output=True, text=True, check=True
    ).stdout.split("\0") if name]


# Every suffix of every tracked file that is still in the working tree, so a citation resolves to the
# one file whose path ends with it. A file that is staged for deletion is not a file the tree has.
suffixes = {}
root_files = set()
for name in tracked(()):
    if not (ROOT / name).is_file():
        continue
    if "/" not in name:
        root_files.add(name)
    parts = name.split("/")
    for start in range(len(parts)):
        suffixes.setdefault("/".join(parts[start:]), []).append(name)

_line_counts = {}
_file_lines = {}


def read(name):
    """The file's text, or `None` when it cannot be read."""
    try:
        return (ROOT / name).read_text(encoding="utf-8", errors="replace")
    except OSError:
        return None


def line_count(name):
    """How many lines the file has, or `None` when it cannot be read. Read once per file."""
    if name not in _line_counts:
        text = read(name)
        _line_counts[name] = None if text is None else len(text.splitlines())
    return _line_counts[name]


def file_lines(name):
    """The file's lines, or `None` when it cannot be read. Read once: several citations share a file.

    Only the symbol measure wants the lines themselves, and only it calls this: the plain gate counts
    lines with `line_count` and lets the text go, so a default run reads no line list and keeps none.
    """
    if name not in _file_lines:
        text = read(name)
        _file_lines[name] = None if text is None else text.splitlines()
    return _file_lines[name]


def locate(rel):
    """`(name, None)` for the one file the citation names, else `(None, why)`.

    `not-a-claim` is not a defect: a name with no directory that matches no tracked file, an absolute
    path, a URL. `missing` and `ambiguous` are the two shapes the caller decides about.
    """
    if (not rel or ":" in rel or SCHEME.match(rel) or PurePosixPath(rel).is_absolute()
            or ".." in PurePosixPath(rel).parts):
        return None, "not-a-claim"
    found = suffixes.get(rel, [])
    # A bare name that also exists at the root is the root file: see the header for the convention.
    if len(found) > 1 and "/" not in rel and rel in root_files:
        found = [rel]
    if len(found) == 1:
        return found[0], None
    if len(found) > 1:
        return None, "ambiguous"
    return (None, "missing") if "/" in rel else (None, "not-a-claim")


def defect_key(defect):
    """Order the list the way a reader opens the pages: page, then line, then rule."""
    rule, where, detail = defect
    page, _, number = where.rpartition(":")
    return (page or where, int(number) if number.isdigit() else 0, rule, detail)


def sep_before(spans, index, line):
    """What the page writes between `spans[index]` and the span before it. `None` for the first one."""
    if index == 0:
        return None
    return line[spans[index - 1][2]:spans[index][1]].strip(" \t()")


def symbol_before(spans, index, line):
    """The identifier the page writes beside the citation at `spans[index]`, or `None`.

    `None` covers both the citation nothing is named beside and the span that is not an identifier:
    the caller does not have to tell those apart, they are the same `no-symbol` class.
    """
    if index == 0:
        return None
    span = spans[index - 1][0]
    # Only the punctuation the pages join a name to its number with, and nothing else, between them.
    if sep_before(spans, index, line) not in JOINS:
        return None
    return span if SYMBOL.match(span) else None


def name_run(spans, index, line, previous):
    """How many names the page lists as one run, ending at the name beside `spans[index]`.

    A page that enumerates names and then numbers — `` `alpha_name`, `beta_name` (`path:1`, `:2`) `` —
    pairs them by order, so the name beside the first number is the last of one run and that number is
    the first of another: the two are in different lists and nothing pairs them. The run is counted
    over the spans the page joins with a list separator, and it carries across a line break when the
    list was wrapped and the line above ends inside it.
    """
    if index == 0 or not SYMBOL.match(spans[index - 1][0]):
        return 0
    run = 1
    at = index - 1
    while at > 0 and sep_before(spans, at, line) in LIST_JOINS and SYMBOL.match(spans[at - 1][0]):
        run += 1
        at -= 1
    if at == 0 and previous.rstrip()[-1:] in (",", "/"):
        run += sum(1 for match in SPAN.finditer(previous) if SYMBOL.match(match.group(1).strip()))
    return run


def number_run(spans, index, line, items):
    """How many numbers the page lists for the citation at `spans[index]`.

    The span's own comma list plus the bare `:N` continuations the page joins to it with `, `:
    `` (`path:436`, `:471`, `:485`) `` lists three numbers under one name.
    """
    run = len(items)
    at = index + 1
    while at < len(spans) and sep_before(spans, at, line) == "," and BARE.match(spans[at][0]):
        run += len(spans[at][0][1:].split(","))
        at += 1
    return run


def is_file_name(symbol, name):
    """Whether `symbol` is the cited file's own name: `ViewportHud` beside `ViewportHud.svelte`.

    A page that writes a component's name beside its file is pointing at the file, not claiming that a
    line of it says `ViewportHud`: the file is named after the component, and its body does not have to
    write the word again.
    """
    return symbol == name.rsplit("/", 1)[-1].split(".", 1)[0]


def claim(spans, index, line, previous, name, items):
    """The identifier the page pairs with the citation at `spans[index]`, or `None`.

    Beside `symbol_before`'s two answers, `None` is also the verdict on the two shapes the page writes
    with a name next to a number but without pairing them: a name listed in a run beside a run of
    numbers, and a name that is the cited file's own. See the header.
    """
    symbol = symbol_before(spans, index, line)
    if symbol is None or is_file_name(symbol, name):
        return None
    if name_run(spans, index, line, previous) > 1 and number_run(spans, index, line, items) > 1:
        return None
    return symbol


def carries(symbol, name, first, last):
    """Whether the cited lines carry `symbol` as a whole identifier, boundaries included.

    A range is read whole: the page cites a span of an impl block or a struct and the name may sit on
    any of its lines. A qualified name is also looked for by its last `::` segment, because the pages
    qualify a member with the type it lives in (`Failure::input`) while the line writes only the member
    (`pub fn input`).
    """
    lines = file_lines(name)
    if lines is None or last > len(lines):
        return False
    wanted = [symbol]
    if "::" in symbol:
        wanted.append(symbol.rsplit("::", 1)[1])
    return any(
        re.search(rf"(?<![A-Za-z0-9_]){re.escape(word)}(?![A-Za-z0-9_])", text)
        for word in wanted
        for text in lines[first - 1:last])


def miss_key(miss):
    """Order the misses the way a reader opens the pages, like `defect_key` does for defects."""
    where, symbol, cited = miss
    page, _, number = where.rpartition(":")
    return (page or where, int(number) if number.isdigit() else 0, symbol, cited)


def out_of_range(name, first, last):
    """`None` when the citation lands inside the file, else what is wrong with it."""
    total = line_count(name)
    if total is None:
        return "the file could not be read, so its lines were not checked"
    if first < 1:
        return f"line {first} is out of range (the file has {total} lines)"
    if first > total:
        return f"line {first} is past EOF (the file has {total} lines)"
    if last is not None:
        if first > last:
            return f"the range is inverted ({first} > {last})"
        if last > total:
            return f"line {last} is past EOF (the file has {total} lines)"
    return None


def main():
    pages = tracked(("*.md",))
    judged = [page for page in pages if not page.startswith(HISTORICAL)]
    excluded = len(pages) - len(judged)
    verified = 0
    bare_skips = 0
    ambiguous_skips = 0
    unanchored_skips = 0
    unattributable = []
    ambiguous = []
    unanchored = []
    defects = []
    # `(where, symbol, cited file, first cited line, last cited line)` for every verified citation that
    # names a symbol, filled only when one of the two flags asks for the measure. The symbol measure
    # reads it after the gate has decided which citations are real, so a citation the gate rejected is
    # never compared with anything.
    named = []

    for page in judged:
        path = ROOT / page
        # A deletion that is staged or simply not committed yet is still in `git ls-files`: its
        # citations are gone with it, and reading it is not this check's business.
        if not path.is_file():
            continue
        fence = None
        try:
            lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        except OSError as exc:
            defects.append(("missing", page, f"could not be read ({exc.__class__.__name__})"))
            continue
        for number, line in enumerate(lines, start=1):
            where = f"{page}:{number}"
            stripped = line.lstrip()
            if fence is not None:
                if stripped.startswith(fence):
                    fence = None
                continue
            opener = FENCE.match(stripped)
            if opener:
                fence = opener.group(1)
                continue
            if SKIP_MARKER in line:
                continue
            # The page's word that the name beside a number is not a claim about that line: the symbol
            # measure leaves it out, the gate's own checks below still run on the line's citations.
            symbol_unaudited = NO_SYMBOL_MARKER in line
            spans = [(match.group(1).strip(), match.start(), match.end())
                     for match in SPAN.finditer(line)]
            anchor = None
            index = 0
            while index < len(spans):
                span, start, end = spans[index]
                consumed = 1
                full = FULL.match(span)
                bare = BARE.match(span)
                if not full and not bare:
                    index += 1
                    continue
                items = (full.group(2) if full else bare.group(1)).split(",")
                # An en-dash range whose upper end is its own plain-number span. The number belongs to
                # this citation, so it is consumed here instead of being read as a citation of nothing.
                if (len(items) == 1 and "-" not in items[0] and index + 1 < len(spans)
                        and UPPER.match(spans[index + 1][0])
                        and line[end:spans[index + 1][1]].strip() in DASHES):
                    items = [f"{items[0]}-{spans[index + 1][0]}"]
                    consumed = 2
                if full:
                    # The anchor is the file named, whether or not this gate can find it: the bare
                    # `:N` that follows belongs to it either way.
                    anchor = full.group(1)
                rel = anchor
                resolved, why = (None, "not-a-claim") if rel is None else locate(rel)
                if rel is None:
                    bare_skips += len(items)
                    unattributable.append(f"{where}: {span}")
                elif why == "ambiguous":
                    ambiguous_skips += len(items)
                    ambiguous.append(f"{where}: {span}")
                elif why == "missing":
                    if full:
                        defects.append(("missing", where, f"`{span}` names no tracked file"))
                    else:
                        # The file the bare `:N` continues is not one this gate can read, so the
                        # continuation is reported with the anchor's class and not as a second defect.
                        unanchored_skips += len(items)
                        unanchored.append(f"{where}: {span}")
                elif why == "not-a-claim" and not full:
                    # A bare span that continues a path this gate cannot read. A full `path:N` that is
                    # not a claim of this repository is not a citation at all, and is not counted.
                    unanchored_skips += len(items)
                    unanchored.append(f"{where}: {span}")
                elif why is None:
                    symbol = claim(spans, index, line,
                                   lines[number - 2] if number >= 2 else "", resolved,
                                   items) if SYMBOLS and not symbol_unaudited else None
                    for item in items:
                        first, _, last = item.partition("-")
                        problem = out_of_range(resolved, int(first), int(last) if last else None)
                        if problem is not None:
                            defects.append(("line", where, f"`{resolved}:{item}` {problem}"))
                        else:
                            verified += 1
                            if symbol is not None:
                                named.append((where, symbol, resolved, int(first),
                                              int(last) if last else int(first)))
                index += consumed

    # The same citation twice on one line is one line and one defect, so the count is the lines printed.
    printed = sorted(set(defects), key=defect_key)
    skipped = bare_skips + ambiguous_skips + unanchored_skips
    skipped_detail = (f" ({bare_skips} bare with no anchor, {ambiguous_skips} ambiguous, "
                      f"{unanchored_skips} unanchored)")
    for item in sorted(unattributable):
        print(f"unattributable  {item}")
    for item in sorted(ambiguous):
        print(f"ambiguous  {item}")
    for item in sorted(unanchored):
        print(f"unanchored  {item}")
    verdict = 0
    if printed:
        for rule, where, detail in printed:
            print(f"{rule}  {where}  {detail}", file=sys.stderr)
        print(f"{len(printed)} defect(s) in citations ({verified} verified, {skipped} skipped"
              f"{skipped_detail}, {len(judged)} file(s) judged, {excluded} excluded)", file=sys.stderr)
        verdict = 1
    else:
        print(f"citations ok: {verified} verified, {skipped} skipped{skipped_detail}, "
              f"{len(judged)} file(s) judged, {excluded} excluded (odd/, docs/old/) — "
              f"paths and line numbers only, not what the lines say")

    if SYMBOLS:
        # One classification per claim, used for both the counts and the printed list, so the matching
        # rule cannot drift between them. The counts are per verified citation and so add up to
        # `verified`; the list is deduplicated by (page line, name, cited span), the way a repeated defect
        # is printed once, so it can hold fewer lines than `not-in-line` claims.
        matched = 0
        missed = set()
        for where, symbol, name, first, last in named:
            if carries(symbol, name, first, last):
                matched += 1
            else:
                missed.add((where, symbol, f"{name}:{first}" if first == last
                            else f"{name}:{first}-{last}"))
        misses = sorted(missed, key=miss_key)
        not_in_line = len(named) - matched
        no_symbol = verified - len(named)
        if STRICT:
            note = (f"strict: {len(misses)} miss(es) are defects" if misses
                    else "strict: no miss(es), nothing to fail")
            shown = misses
        else:
            note = "measurement only: it reports, it does not fail"
            # The note counts the list it is talking about, never the per-citation total: a page that
            # writes the same miss twice on one line is one printed line.
            if len(misses) > 20:
                note += f" (showing 20 of {len(misses)})"
            shown = misses[:20]
        print(f"symbols: {matched} matched, {not_in_line} not-in-line, {no_symbol} no-symbol"
              f" — {note}")
        for where, symbol, cited in shown:
            print(f"symbol-miss  {where}  {symbol} → {cited}")
        if STRICT and misses:
            verdict = 1
    return verdict


sys.exit(main())
PY
