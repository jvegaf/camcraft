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
# What counts as a citation:
#   * an inline code span whose whole content is `path:N` or `path:N-M`, where the path is
#     repository-relative: it carries a `/`, has no scheme and is not absolute. A shorthand like
#     `lib.rs:1180` names a file the gate cannot locate (the docs write it after naming the crate in
#     prose), and a version range or a time in prose is not a citation at all, so neither is counted.
#     That is the same line `scripts/check-gaps-states.sh` draws for the citations of its document.
#   * a bare `:N` or `:N-M` span attaches to the file named by the nearest preceding full `path:N`
#     citation **on the same line**, which is how the docs write a list of lines:
#     `(`src-tauri/src/lib.rs:2264`, `:2304`)`. A bare citation with no such anchor on its line is
#     reported as unattributable on stdout and skipped, never counted as a defect: it may well be
#     correct, and this gate cannot see which file it means.
#
# A citation resolves to the one tracked file its path ends with, because the docs cite a crate from
# the crate's own root (`cam-store/src/document.rs`) while the file lives under `src-tauri/crates/`.
# A path that ends two or more tracked files names none of them in particular: it is skipped, not
# failed.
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
# page and then by line, plus a final summary, and exit 1. Skips that a reader can act on print on stdout as `unattributable  <where>:
# <span>`. With no defect it prints `citations ok: <n> verified, <n> skipped, <n> file(s) judged,
# <n> excluded (odd/, docs/old/) — paths and line numbers only, not what the lines say` and exits 0.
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
# The whole content of the span, so a span that is a sentence around a citation is prose, not a claim.
# The path is at least one character: a bare `:9` is the next rule, not an empty path.
FULL = re.compile(r"^(\S+?):(\d+)(?:-(\d+))?$")
BARE = re.compile(r"^:(\d+)(?:-(\d+))?$")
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
for name in tracked(()):
    if not (ROOT / name).is_file():
        continue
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

    `not-a-claim` is not a defect: a shorthand the docs write after naming the crate in prose, an
    absolute path, a URL. `missing` and `ambiguous` are the two shapes the caller decides about.
    """
    if (not rel or ":" in rel or SCHEME.match(rel) or "/" not in rel
            or PurePosixPath(rel).is_absolute() or ".." in PurePosixPath(rel).parts):
        return None, "not-a-claim"
    found = suffixes.get(rel, [])
    if not found:
        return None, "missing"
    if len(found) > 1:
        return None, "ambiguous"
    return found[0], None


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
    skipped = 0
    unattributable = []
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
            anchor = None
            for match in SPAN.finditer(line):
                span = match.group(1).strip()
                full = FULL.match(span)
                if full:
                    rel = full.group(1)
                    # The anchor is the file named, whether or not this gate can find it: the bare
                    # `:N` that follows belongs to it either way.
                    anchor = rel
                    name, why = locate(rel)
                    if why == "not-a-claim":
                        continue
                    if why == "missing":
                        defects.append(("missing", where, f"`{span}` names no tracked file"))
                        continue
                    if why == "ambiguous":
                        skipped += 1
                        continue
                    first = int(full.group(2))
                    last = int(full.group(3)) if full.group(3) is not None else None
                    problem = out_of_range(name, first, last)
                    if problem is not None:
                        defects.append(("line", where, f"`{span}` {problem}"))
                        continue
                    verified += 1
                    continue
                bare = BARE.match(span)
                if not bare:
                    continue
                if anchor is None:
                    unattributable.append(f"{where}: {span}")
                    skipped += 1
                    continue
                name, why = locate(anchor)
                if why is not None:
                    # The path it continues is not one this gate can read, so the continuation is not
                    # either. It is skipped with its anchor instead of being failed on its own.
                    skipped += 1
                    continue
                first = int(bare.group(1))
                last = int(bare.group(2)) if bare.group(2) is not None else None
                problem = out_of_range(name, first, last)
                if problem is not None:
                    defects.append(("line", where, f"`{anchor}{span}` {problem}"))
                    continue
                verified += 1

    for item in sorted(unattributable):
        print(f"unattributable  {item}")
    if defects:
        for rule, where, detail in sorted(set(defects), key=defect_key):
            print(f"{rule}  {where}  {detail}", file=sys.stderr)
        print(f"{len(defects)} defect(s) in citations ({verified} verified, {skipped} skipped, "
              f"{len(judged)} file(s) judged, {excluded} excluded)", file=sys.stderr)
        return 1
    print(f"citations ok: {verified} verified, {skipped} skipped, {len(judged)} file(s) judged, "
          f"{excluded} excluded (odd/, docs/old/) — "
          f"paths and line numbers only, not what the lines say")
    return 0


sys.exit(main())
PY
