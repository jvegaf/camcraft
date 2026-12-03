#!/usr/bin/env python3
"""Measure the corpus into one document, with a time bound on every artefact.

The harness has two halves and this is the first: `parity-measure` knows how to read one artefact, and
this script drives it once per artefact so that a layer that does not terminate is bounded by
`timeout(1)` and recorded as `status: "timeout"` instead of hanging CI. A function call cannot be
interrupted from inside the process; a process can.

An artefact pinned as `skipped` in its golden is intentionally not measured or compared now (a
budget-closure decision recorded in the golden). The harness carries that status through without
running the measurer, so CI and local hooks do not spend time on it.

That is the cheap default, and on its own it is a blind spot: if a `skipped` artefact is never
measured again, nothing can ever discover that it started to work — which is how 23 working artefacts
of this corpus stayed invisible (task 114 L-cierre). `--measure-skipped` is the way out, and `run.sh
--update` passes it because a re-pin is exactly the moment an artefact may be un-skipped. It has one
safety rule: an artefact a golden pins `skipped` that still does not finish within the bound stays
`skipped` and is not pinned as `timeout`. A bound is not a measurement, and a `timeout` in a golden
would record the harness' patience instead of the defect that keeps those layers from composing — the
one named in `odd/tasks/122-arrangement-fallback-cost.md`. Their names and that reason are printed on
every run that measures them. A re-pin also measures every artefact under the greater of its pinned
bound and the header default (`repin_budget()`), so a bound the harness once derived from a failure
cannot lock a layer out of ever being measured again.

The document this prints is what `run.sh` compares against the goldens and, with `--update`, what it
splits into one `parity.json` per board (a board's golden is stored next to the board, so a diff over
one board is a diff over one file):

    {
      "flatten_tolerance_mm": 0.01,
      "timeout_seconds": 90,
      "boards": {
        "<slug>": {
          "top":    {"status": "refused", "polygons": 0, "contour_area_mm2": 0.0, "points": 0,
                     "seconds": 3.4, "timeout_seconds": 30},
          "drill":  {"status": "parsed", "tools": 13, "features": 251,
                     "seconds": 0.2, "timeout_seconds": 30}
        }
      }
    }

The header's `timeout_seconds` is the default bound; every artefact entry carries its own, derived from
its own measurement (`max(header default, 30, ceil(seconds * 1.5))`, task 122 S17), and the transient
`seconds` is the clock that derivation reads. `seconds` is dropped when the golden is written, the way
`folded` is. The header's default is a floor of that derivation and not only a fallback: an artefact
bound may sit above the default it replaces, never below it, because that default is the bound the
corpus already tolerated (S17(b)).

`status` is one of `parsed`, `refused`, `timeout`, `skipped`, `error`. Everything else is a number the
comparison checks; the parser's own refusal message is not stored, because a golden should move when
the geometry moves, not when a diagnostic is reworded. `collect.py` prints the reasons to stderr so a
person can read them without them becoming part of the fixture.

Keys are sorted and floats are written with Python's shortest round-trip repr, so two runs that measure
the same thing produce the same bytes.
"""

import concurrent.futures
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path

FLATTEN_TOLERANCE_MM = 0.01

# The chord error the goldens record, and it is `cam_geom::DEFAULT_CHORD` — the kernel's floor, which is
# also what `parity-measure` flattens at (`TolerancePolicy::standard()`, one policy for the image, the
# chord and the dedup band alike). It sat at `0.001` while the harness measured below the floor by a
# declared exception (task 121 S5); task 114's owner decision retired that exception, so the recorded
# number moves with the measurement and a re-pin writes `0.01`. Unlike every other number here it is
# **not** derived from the measurer, so the day `DEFAULT_CHORD` moves, this literal has to move with it
# in the same commit — the cross-check in `crates/cam-geom/tests/parity.rs` is what catches the split.

# The bound an artefact gets before it is recorded as `timeout` instead of hanging the job.
#
# Ninety seconds since task 122 T10, and the number is still about stability rather than about
# patience. It was sixty from the 2026-12-01 re-pin, and sixty was decided while the layers that
# terminate slowly were `skipped` and nobody measured them; measuring them (task 114 L-cierre) showed
# two artefacts that **refuse** only after the whole fallback has drained, so the bound sat at twice the
# slowest of those. At sixty `kicad-4l-pours/silk-top` took the parity measurer **74 s**, so the harness
# recorded a bound where there was a measurement and that layer's geometry was never checked at all; the
# owner's decision (task 122 S13) was to raise the bound and let it be measured, at the cost of the
# ~34 s the layer adds to a full run.
#
# Every wall clock in this comment is one instrument's, and it says which one (task 122 S16). The 74 s
# above and the two refusals below are the **parity measurer** — `scripts/parity/measure`, release, one
# artefact per process: it reads the file, parses it, composes the image through `image_folding` and
# then sums each boundary's absolute area and tessellates it for the golden's `points`
# (`scripts/parity/measure/src/main.rs:72-125`). The fold count is not part of that cost: `compose`
# counts folds, applies and trees as it goes and returns them (`crates/cam-gerber/src/lib.rs:367-373`,
# `:904`), so `image`, `image_folding` and `image_trees_by_side` run the same pass. Task 122's own
# instruments therefore report a **smaller** number for the same layer, and are not contradicting this
# one: `crates/cam-gerber/tests/fallback_cost.rs:749-752` times `Gerber::image_trees_by_side` around
# `compose` with the parse outside the stopwatch and prints **67.395 s**, and the replica in
# `crates/cam-gerber/tests/union_tree_cost.rs` books **66.262 s** end to end (task 122 L21). The
# bound is set against the measurer's figure because
# the measurer is the process it bounds — `measure()` below hands one artefact to `parity-measure` under
# `timeout(1)`. Since task 122 T16 it also records that artefact's own wall clock, and the golden pins a
# bound per artefact derived from it (`max(header default, 30, ceil(seconds * 1.5))`), so this constant is
# the **default** for an artefact whose golden carries no bound of its own — not the bound every artefact
# shares (S17).
#
# What the margin buys, and what it does not. Ninety is **1,21×** the measurer's 74 s, not the double
# the earlier rule asked for, so it has to be said instead of assumed: it buys sixteen seconds of
# headroom over that figure, on the host and in the build it was taken in, and no more than sixteen,
# because `worker_count()` below runs four measurers at once by default (`CAMCRAFT_PARITY_JOBS` raises
# it to at most eight) and the 74 s does not record how many of the other slots were busy. It buys no
# immunity either, because a layer that composes in 92 s is recorded as a bound again and a slower or
# busier host moves that line. It buys no accuracy either: the bound is the harness' patience, not the
# product's tolerance, so nothing here shortens geometry, lowers a tolerance or skips a layer to fit
# inside it (task 122 S5), and it is not the board-composition ceiling of task 119 (task 122 S6) — a
# different number in a different gate.
#
# The history the earlier rule was decided on, kept because it explains the shape of the number. The
# bound was thirty while those layers were `skipped`; un-skipping them (task 114 L-cierre) showed
# `kicad-4l-pours/bottom` and `substitute-altium/inner1` refusing only after the whole fallback had
# drained, in 40,5 s and 27,8 s of parity-measurer wall clock. At a thirty-second bound they landed on
# either side of the line from run to run, so the goldens would disagree with the tree on a measurement
# nobody changed, and the two refusals would be recorded as hangs — the exact mistake task 122 S1 is
# about. Sixty was
# the double of the slowest layer that did terminate, 40,5 s, so the split was stable instead of a coin
# flip. (Task 114 L-clasificación decided that raise on the numbers of that measurement; task 122 T10 is
# where it moved again.)
#
# The bound is recorded in every golden, so changing it is a change to review, never a silent retune.
# `CAMCRAFT_PARITY_TIMEOUT_SECONDS` overrides it for local experiments; comparisons against committed
# goldens will only match when the recorded bound matches. It is the header's default, so an artefact that
# pins its own bound is measured under that one and is not affected by a retune here.
def timeout_seconds() -> int:
    override = os.environ.get("CAMCRAFT_PARITY_TIMEOUT_SECONDS")
    if override:
        try:
            value = int(override)
            if value > 0:
                return value
        except ValueError:
            pass
    return 90


TIMEOUT_SECONDS = timeout_seconds()


def derived_budget(seconds: float, header_default: int = 30) -> int:
    """The bound an artefact's golden pins, derived from that artefact's own measurement.

    Task 122 S17: a bound per artefact instead of one ceiling every layer shares, so a layer that measures
    74 s stops sharing a budget with one that measures 3 s. The 30 s floor keeps a fast artefact's bound
    off the noise of a busy host.

    The board's header default is a third term and not just a fallback (`header_default`, passed by
    `measure()` from `header_budget()`): a per-artefact bound may sit **above** the default it replaces,
    never below it. That default is the bound the corpus already tolerated, so deriving a tighter one
    from a faster host would turn a measurement into a bound — `kicad-4l-pours/silk-bottom` measured
    66,7 s on the verifying host against a 51 s pin taken from a host where it took ~34 s, and a bound
    derived from that 34 s (51) reads `timeout` where the shared 90 s bound read `refused` (S17(b)). The
    default of 30 is the floor of a call made with no header at all.

    The 1,5 factor is a policy choice for the headroom an artefact's own bound carries, not a restatement
    of what the old ceiling gave: the shared 90 s bound was only 90 / 74 = 1,21× the measurer's slowest
    layer, so 1,5 is more headroom than that ceiling ever bought. It is chosen, and it is reviewable: the
    value lands in every golden, so retuning it is a diff like the ceiling was.
    """
    return max(header_default, 30, math.ceil(seconds * 1.5))


ROLES = (
    "top",
    "bottom",
    "mask-top",
    "mask-bottom",
    "silk-top",
    "silk-bottom",
    "outline",
    "drill",
)


def artefacts_of(board: Path) -> dict[str, Path]:
    """The measured artefacts of one board, keyed by role, in role order."""
    found = {}
    for role in ROLES:
        for suffix in (".gbr", ".drl"):
            candidate = board / f"{role}{suffix}"
            if candidate.is_file():
                found[role] = candidate
                break
    for extra in sorted(board.glob("inner*.gbr")):
        found[extra.stem] = extra
    return found


def measure(binary: Path, artefact: Path, budget: int, header_default: int) -> tuple[dict, str]:
    """Run the measurer on one artefact under its own budget: its JSON object, and the reason when it
    measured nothing.

    `budget` is this artefact's bound — `artefact_budget()` on a check, `repin_budget()` on a re-pin —
    and it is the one enforced, so one slow
    layer cannot turn another layer's measurement into a bound. `header_default` is the board golden's
    header bound, the floor `derived_budget()` applies to what this measurement writes. The monotonic
    clock around the run is the artefact's own wall clock: it is carried as `seconds` for the golden
    writer to derive `timeout_seconds` from and is then dropped, because a golden pins the budget and not
    the run that produced it.
    """
    command = [str(binary), str(artefact)]
    started = time.monotonic()
    try:
        completed = subprocess.run(
            command, capture_output=True, text=True, timeout=budget
        )
    except subprocess.TimeoutExpired:
        seconds = time.monotonic() - started
        kind = "tools" if artefact.suffix == ".drl" else "polygons"
        zero = {"tools": 0, "features": 0} if kind == "tools" else {
            "polygons": 0,
            "contour_area_mm2": 0.0,
            "points": 0,
        }
        # A timeout is a bound, not a measurement, so there is nothing to derive a new bound from: the
        # artefact keeps the budget it was given. Deriving one from an elapsed clock that is the budget
        # itself would grow the bound by half on every re-pin of a layer that never finishes.
        return {
            "status": "timeout",
            **zero,
            "seconds": seconds,
            "timeout_seconds": budget,
        }, f"did not finish within {budget}s"
    seconds = time.monotonic() - started

    if completed.returncode != 0:
        # A non-zero exit that is not the timeout is the measurer *failing*, not the reader refusing:
        # a panic, an allocation failure, a killed process. Reporting it as `refused` would make it
        # indistinguishable from a parser refusal — and for an artefact already pinned as refused that
        # reads as "matches the goldens" while the measurement never happened. It gets its own status,
        # so the comparison fails and `--update` cannot quietly re-pin a crash.
        message = completed.stderr.strip().splitlines()
        reason = message[-1] if message else f"exit {completed.returncode}"
        detail = f"measurer exited {completed.returncode}: {reason}"
        kind = "tools" if artefact.suffix == ".drl" else "polygons"
        zero = {"tools": 0, "features": 0} if kind == "tools" else {
            "polygons": 0,
            "contour_area_mm2": 0.0,
            "points": 0,
        }
        return {
            "status": "error",
            **zero,
            "seconds": seconds,
            "timeout_seconds": derived_budget(seconds, header_default),
        }, detail

    measured = json.loads(completed.stdout)
    measured["seconds"] = seconds
    measured["timeout_seconds"] = derived_budget(seconds, header_default)
    if measured["status"] == "parsed":
        return measured, ""
    # The measurer prints the reader's own refusal to stderr; carry it into the report instead of
    # replacing it with a fixed phrase, so a run says why a layer was refused.
    detail = completed.stderr.strip().splitlines()
    return measured, detail[-1] if detail else "refused by the reader"


def worker_count() -> int:
    """Bounded parallelism for the per-artefact measurer processes.

    Each artefact runs in its own process with a fixed timeout, so a handful of workers cuts the wall
    time of a corpus run substantially without changing what is measured. The cap keeps a local push
    from saturating the machine. `CAMCRAFT_PARITY_JOBS` overrides the default when set to a positive
    integer (capped at 8).
    """
    jobs = min(os.cpu_count() or 1, 4)
    override = os.environ.get("CAMCRAFT_PARITY_JOBS")
    if override:
        try:
            value = int(override)
            if value > 0:
                jobs = value
        except ValueError:
            pass
    return max(1, min(jobs, 8))


def zero_measurement(artefact: Path, status: str) -> dict:
    kind = "tools" if artefact.suffix == ".drl" else "polygons"
    zero = {"tools": 0, "features": 0} if kind == "tools" else {
        "polygons": 0,
        "contour_area_mm2": 0.0,
        "points": 0,
    }
    return {"status": status, **zero}


def assumed_timeout(artefact: Path) -> dict:
    return zero_measurement(artefact, "timeout")


# Where the reason a still-hanging artefact stays `skipped` is written down. A golden has no field for
# a reason (adding one is a schema change to review on its own), so the harness names the document that
# carries it instead of leaving a bare `"status": "skipped"` behind.
SKIP_REASON_DOC = "odd/tasks/122-arrangement-fallback-cost.md L5"


def document(
    corpus: Path,
    binary: Path,
    assume_known_timeouts: bool = False,
    measure_skipped: bool = False,
    only_boards: list[str] | None = None,
) -> dict:
    workers = worker_count()
    boards = {}
    not_measured: list[str] = []
    assumed_timeouts: list[str] = []
    still_skipped: list[str] = []
    unskipped: list[str] = []
    # `folded` is how many boundary pieces the kernel contracted into their neighbours (see
    # `cam_gerber::Gerber::image_folding`). It is a diagnostic of the arrangement, not a property of the
    # artefact, so it is reported here and never pinned: a fold flood has to be visible without a
    # golden going stale behind it.
    fold_report: list[str] = []
    for board in sorted(
        path
        for path in corpus.iterdir()
        if path.is_dir() and (not only_boards or path.name in only_boards)
    ):
        items = list(artefacts_of(board).items())
        pinned_skipped = pinned_skips(board)
        # `--measure-skipped` measures them instead of carrying them through; everything below then
        # treats a still-hanging one as skipped again, so the pin cannot record a bound.
        skipped = {} if measure_skipped else dict(pinned_skipped)
        if assume_known_timeouts:
            for role, artefact in items:
                if golden_status(board, role) == "timeout":
                    # A `timeout` is a bound, not a `skipped` record: the reason says which one this
                    # is, so the advisory below never calls a carried timeout a pinned skip.
                    skipped.setdefault(
                        role, "assumed timeout (pinned in the golden as `timeout`; not measured this run)"
                    )
        to_measure = [(role, artefact) for role, artefact in items if role not in skipped]
        # Which budget a measurement gets depends on what the run is for (R3-002): a check enforces the
        # artefact's pinned bound, because that is the promise its golden makes; a re-pin takes
        # `repin_budget()` so a bound derived from a failure cannot keep the artefact from being measured
        # now. `--measure-skipped` is how `run.sh --update` re-pins, so it is the re-pin signal here.
        budget_of = repin_budget if measure_skipped else artefact_budget
        measured = {}
        reasons = {}

        for role, artefact in items:
            if role in skipped:
                status = golden_status(board, role) or "skipped"
                measured[role] = zero_measurement(artefact, status)
                # `measured: false` is how a consumer can tell a carried record from a measurement:
                # the entry's numbers are the golden's (zeros), so comparing them with the golden
                # would find a match where nothing was measured. `compare.py` fails the gate on a
                # carried `skipped` and counts neither carried kind as compared. Like `seconds`, it
                # is dropped when a golden is written (run.sh): a golden records a measurement or a
                # pin, never this run's bookkeeping.
                measured[role]["measured"] = False
                reasons[role] = (artefact, skipped[role])

        if to_measure:
            with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as executor:
                header = header_budget(board)
                futures = {
                    executor.submit(measure, binary, artefact, budget_of(board, role), header): (
                        role,
                        artefact,
                    )
                    for role, artefact in to_measure
                }
                for future in concurrent.futures.as_completed(futures):
                    role, artefact = futures[future]
                    value, reason = future.result()
                    measured[role] = value
                    reasons[role] = (artefact, reason)

        if measure_skipped:
            for role, artefact in items:
                if role not in pinned_skipped:
                    continue
                status = measured[role].get("status")
                if status == "timeout":
                    # Measured, and it still does not finish. It goes back to `skipped` deliberately:
                    # `timeout` would pin the bound and hide the defect, which is what made a kernel
                    # refusal look like slowness for three tasks (task 122 S1).
                    measured[role] = zero_measurement(artefact, "skipped")
                    reasons[role] = (
                        artefact,
                        f"does not finish within {budget_of(board, role)}s; stays skipped",
                    )
                    still_skipped.append(f"{board.name}/{artefact.name}")
                else:
                    unskipped.append(f"{board.name}/{artefact.name}: {status}")

        ordered = {}
        for role, artefact in items:
            ordered[role] = measured[role]
            # An artefact that was not run has no clock to derive a bound from: it keeps the budget its
            # golden gives it (its own, else the header), so a re-pin keeps the field a measured artefact
            # would have been given instead of dropping it.
            if "timeout_seconds" not in ordered[role]:
                ordered[role]["timeout_seconds"] = artefact_budget(board, role)
            folded = ordered[role].get("folded")
            if folded:
                fold_report.append(f"{board.name}/{artefact.name}: {folded}")
            artefact_path, reason = reasons[role]
            if role in skipped:
                # `skipped` is a budget-closure record, not a measurement: the artefact is carried
                # through without being run, so a crash or a parser regression in it is invisible to
                # this run. The skip is kept (the budget decision stands) and named, one line per
                # artefact, so the output says what was not checked and why — silence here read as
                # "checked and fine".
                kind = "SKIPPED" if role in pinned_skipped else "NOT MEASURED"
                if role in pinned_skipped:
                    not_measured.append(f"{board.name}/{artefact_path.name}")
                else:
                    assumed_timeouts.append(f"{board.name}/{artefact_path.name}")
                print(
                    f"  advisory: {board.name}/{artefact_path.name}: {kind} — {reason}; "
                    "not measured and not compared, so nothing about it was checked",
                    file=sys.stderr,
                )
            elif role in pinned_skipped and ordered[role]["status"] == "skipped":
                # Measured this run, and it still does not finish. The golden keeps `skipped`, so the
                # artefact is still not compared; saying that here is the difference between "checked
                # and fine" and "known not to terminate, reason elsewhere". It is listed once, in the
                # summary below, and not again as "not measured" — it was measured.
                print(
                    f"  advisory: {board.name}/{artefact_path.name}: SKIPPED — measured, {reason} "
                    f"rather than pinned as `timeout`; the defect behind it is named in "
                    f"{SKIP_REASON_DOC}, not in the golden",
                    file=sys.stderr,
                )
            elif role in pinned_skipped:
                print(
                    f"  {board.name}/{artefact_path.name}: un-skipped — the golden pinned `skipped` "
                    f"and it measures `{ordered[role]['status']}` now",
                    file=sys.stderr,
                )
            elif reason:
                print(
                    f"  {board.name}/{artefact_path.name}: {ordered[role]['status']} — {reason}",
                    file=sys.stderr,
                )
        boards[board.name] = ordered
    if fold_report:
        print(
            f"advisory: {len(fold_report)} artefact(s) folded boundary pieces into their neighbours",
            file=sys.stderr,
        )
        for line in fold_report:
            print(f"  folded: {line}", file=sys.stderr)
    if not_measured:
        print(
            f"advisory: {len(not_measured)} artefact(s) are pinned `skipped` and were not compared; "
            "a crash or a regression in them stays invisible until one is measured with "
            "`collect.py --measure-skipped` (the flag `run.sh --update` passes) — a plain check "
            "fails while one is carried",
            file=sys.stderr,
        )
    if assumed_timeouts:
        print(
            f"advisory: {len(assumed_timeouts)} artefact(s) were carried as `timeout` without being "
            "measured (`--assume-known-timeouts`); a layer that now terminates stays invisible, so "
            "this run is a degraded check",
            file=sys.stderr,
        )
    if still_skipped:
        print(
            f"advisory: {len(still_skipped)} artefact(s) were measured this run, still do not finish "
            f"within their per-artefact bound, and stay `skipped` instead of being pinned as `timeout`; "
            f"their defects are named in {SKIP_REASON_DOC}, not in the golden:",
            file=sys.stderr,
        )
        for name in still_skipped:
            print(f"  still skipped: {name}", file=sys.stderr)
    if unskipped:
        print(
            f"advisory: {len(unskipped)} artefact(s) the goldens pinned `skipped` now measure "
            "something; they are measurements, not bounds:",
            file=sys.stderr,
        )
        for line in unskipped:
            print(f"  un-skipped: {line}", file=sys.stderr)
    return {
        "flatten_tolerance_mm": FLATTEN_TOLERANCE_MM,
        "timeout_seconds": TIMEOUT_SECONDS,
        "boards": boards,
    }


def load_golden(board: Path) -> dict:
    golden_path = board / "parity.json"
    if not golden_path.is_file():
        return {}
    try:
        return json.loads(golden_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}


def golden_status(board: Path, role: str) -> str | None:
    value = load_golden(board).get("artefacts", {}).get(role, {})
    status = value.get("status")
    return status if isinstance(status, str) else None


def header_budget(board: Path) -> int:
    """The golden's header default: the bound an artefact without a bound of its own is measured under.

    Task 122 S17(c): the header keeps existing for that, and `TIMEOUT_SECONDS` is the last resort — a
    board whose golden is missing, or one written before the header carried the field.
    """
    header = load_golden(board).get("timeout_seconds")
    if (
        isinstance(header, (int, float))
        and not isinstance(header, bool)
        and math.isfinite(header)
        and header > 0
    ):
        return math.ceil(header)
    return TIMEOUT_SECONDS


def artefact_budget(board: Path, role: str) -> int:
    """The bound this artefact is measured under when the run is a check.

    Task 122 S17(a): the budget belongs to the artefact. Its own pinned `timeout_seconds` wins, then the
    golden's header (every golden written before this field exists has only that), and `TIMEOUT_SECONDS`
    is the last resort — a board whose golden is missing, or a role the golden does not know yet.
    """
    entry = load_golden(board).get("artefacts", {}).get(role)
    own = entry.get("timeout_seconds") if isinstance(entry, dict) else None
    if isinstance(own, int) and not isinstance(own, bool) and own > 0:
        return own
    return header_budget(board)


def repin_budget(board: Path, role: str) -> int:
    """The bound this artefact is measured under when the run re-pins its golden (R3-002).

    A re-pin writes the artefact's next pinned bound, so it is the one run that must not inherit a bound
    derived from a failure. A `refused` entry is refused in a short wall clock, `derived_budget()` takes
    that to the 30 s floor, and the next `--update` would then time the layer out at 30 s and re-pin the
    timeout instead of measuring it — a layer that became parseable could never say so without a manual
    budget edit. So a re-pin measures under the greater of the artefact's own bound and the header
    default: a bound can only grow here, never shrink the artefact's chance to be measured. What the run
    then records is still `derived_budget()` of the clock this run measured, so the pinned value stays
    what was measured and not what the run was allowed.
    """
    return max(artefact_budget(board, role), header_budget(board))


def pinned_skips(board: Path) -> dict[str, str]:
    """Artefacts whose committed golden marks them as intentionally skipped.

    A skipped golden means "do not measure or compare this artefact now". Unlike a timeout, this is a
    deliberate budget-closure record, so it is carried through even on a normal run: measuring it would
    spend time on a layer nobody is checking yet.
    """
    artefacts = load_golden(board).get("artefacts", {})
    return {
        role: "skipped (pinned in golden; not checked)"
        for role, value in artefacts.items()
        if value.get("status") == "skipped"
    }


def known_timeouts(board: Path) -> set[str]:
    """Artefacts whose committed golden is already a timeout.

    Skipping them is an opt-in local speedup: it cannot discover that a layer now finishes, so it must
    never be used when pinning goldens.
    """
    artefacts = load_golden(board).get("artefacts", {})
    return {role for role, value in artefacts.items() if value.get("status") == "timeout"}


def main() -> int:
    args = [a for a in sys.argv[1:] if a != "--"]
    assume_known = False
    measure_pinned_skips = False
    positional = []
    usage = (
        "usage: collect.py [--assume-known-timeouts] [--measure-skipped] "
        "<corpus-root> <parity-measure> [board ...]"
    )
    for arg in args:
        if arg == "--assume-known-timeouts":
            assume_known = True
        elif arg == "--measure-skipped":
            measure_pinned_skips = True
        elif arg.startswith("--"):
            print(usage, file=sys.stderr)
            return 2
        else:
            positional.append(arg)

    if len(positional) < 2:
        print(usage, file=sys.stderr)
        return 2
    corpus, binary = Path(positional[0]), Path(positional[1])
    if not corpus.is_dir():
        print(f"ERROR: {corpus} is not a corpus directory", file=sys.stderr)
        return 2
    if not os.access(binary, os.X_OK):
        print(f"ERROR: {binary} is not executable; build it first", file=sys.stderr)
        return 2

    # Re-pinning one board at a time is how an update stays inside a bounded command: the artefact
    # bound is per artefact, so a whole-corpus pass can be as long as the slowest board times six.
    only_boards = positional[2:]
    unknown = sorted(set(only_boards) - {path.name for path in corpus.iterdir() if path.is_dir()})
    if unknown:
        print(f"ERROR: {corpus} holds no board named {unknown}", file=sys.stderr)
        return 2

    measured = document(
        corpus,
        binary,
        assume_known_timeouts=assume_known,
        measure_skipped=measure_pinned_skips,
        only_boards=only_boards,
    )
    print(json.dumps(measured, indent=2, sort_keys=True))
    parsed = sum(
        1
        for board in measured["boards"].values()
        for value in board.values()
        if value["status"] == "parsed"
    )
    total = sum(len(board) for board in measured["boards"].values())
    print(f"{parsed} parsed, {total - parsed} not parsed, of {total} artefacts", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
