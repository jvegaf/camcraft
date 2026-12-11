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
# line that quotes a citation on purpose, and it is not read. Fenced code blocks are examples too, so
# nothing inside ``` or ~~~ is read either. Only tracked `.md` files are read, from the repository
# root, standard library only, so CI needs no toolchain.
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

python3 - <<'PY'
import re
import subprocess
import sys
from pathlib import Path, PurePosixPath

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
# Pages that describe the tree as it was, not as it is. See the header: they are counted, never judged.
HISTORICAL = ("odd/", "docs/old/")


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


def line_count(name):
    if name not in _line_counts:
        try:
            text = (ROOT / name).read_text(encoding="utf-8", errors="replace")
            _line_counts[name] = len(text.splitlines())
        except OSError:
            _line_counts[name] = None
    return _line_counts[name]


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
                    for item in items:
                        first, _, last = item.partition("-")
                        problem = out_of_range(resolved, int(first), int(last) if last else None)
                        if problem is not None:
                            defects.append(("line", where, f"`{resolved}:{item}` {problem}"))
                        else:
                            verified += 1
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
    if printed:
        for rule, where, detail in printed:
            print(f"{rule}  {where}  {detail}", file=sys.stderr)
        print(f"{len(printed)} defect(s) in citations ({verified} verified, {skipped} skipped"
              f"{skipped_detail}, {len(judged)} file(s) judged, {excluded} excluded)", file=sys.stderr)
        return 1
    print(f"citations ok: {verified} verified, {skipped} skipped{skipped_detail}, "
          f"{len(judged)} file(s) judged, {excluded} excluded (odd/, docs/old/) — "
          f"paths and line numbers only, not what the lines say")
    return 0


sys.exit(main())
PY
