#!/usr/bin/env bash
# Compare the cam-geom kernel benches against the committed Criterion baseline, or re-pin that
# baseline on the reference host.
#
# Criterion exits 0 even when it prints "Performance has regressed", so this script reads the
# comparison output and fails on its own. The committed baseline is copied into the workspace
# target directory (where cargo actually reads it), never the other way round: `--bless` is the only
# path that writes the committed baseline, and it copies `new` -> `committed`.
#
# The committed baseline is an ABSOLUTE time measured on one host, so both modes refuse to run on a
# different CPU class. See REFERENCE_* below; a new reference host is a deliberate change to those
# constants plus a `--bless` run on that host, in the same change.
#
# Modes (no arguments means `compare`):
#   check_regression.sh                 run the benches, compare `new` against `committed`, fail on
#                                       a measured slowdown above the threshold
#   check_regression.sh --bless         run the benches on the reference host and copy every
#                                       `new` measurement over `committed` in place, listing what it
#                                       updated; review with `git diff`, revert with `git checkout`
#   check_regression.sh --check-host    refuse (non-zero, naming expected/found CPU) unless this is
#                                       the reference host; run by the CI bench job before comparing
#   check_regression.sh --help          this text
#
# Any other argument is passed through to Criterion (for example `--noplot`).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE="cam-geom"
BENCH="kernel"
# Repo root: benches -> cam-geom -> crates -> src-tauri -> repo.
WORKSPACE_ROOT="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
BASE_SRC="$SCRIPT_DIR/baselines/criterion"
BASE_DST="$WORKSPACE_ROOT/target/criterion"
BENCH_SRC="$SCRIPT_DIR/$BENCH.rs"
# The host every committed baseline was measured on (`odd/reports/ncc-regression.md` names it).
# Criterion compares absolute times, so another CPU class shifts them all and produces a red that is
# not a code regression. Keeping the number with the model keeps "which host" auditable.
REFERENCE_CPU_MATCH="i7-10875H"
REFERENCE_CPU_MODEL="Intel(R) Core(TM) i7-10875H CPU @ 2.30GHz"
REFERENCE_CPUS=16
# 10 % relative slowdown is a regression. Well above ordinary run-to-run noise on the reference host
# and far below the 3.4x NCC regression this gate was built to catch. The decision is relative: it
# reads Criterion's own "change: [low mid high]" line and rejects a measured (mid) slowdown above it.
THRESHOLD_PCT=10
# Scale rule: a bench whose measured time — the `mid` of Criterion's `time: [low mid high]` line — is
# below 1 ms is printed as informational and does NOT decide the red; at 1 ms or more the 10 %
# threshold blocks. The rule comes from the measured time, not from a list of bench names: a list
# would age out at the first new bench. Evidence, three runs of the same binary against the same
# baselines (mid of each `time:` line):
#   geom/combine_union_rect_overlap   78,5 µs   84,1 µs   86,2 µs   (+9,8 % min -> max)
#   geom/offset_circle                34,3 µs   35,3 µs   34,1 µs   (+3,7 % min -> max)
# The kernel benches both measure under 1 ms and move between runs of the same binary, so any 10 %
# threshold makes them flap against any baseline: the red would report host noise, not a code
# regression. The rule is provisional in the measured sense: there is no cam-geom bench at 1 ms or
# more today, and the day one exists it blocks without touching this list, because the scale is read
# from the `time:` line. An informational bench still prints its `change:` line, so a human who
# dispatches `bench` sees the number.
INFORMATIVE_MAX_MS=1

usage() {
  cat <<'EOF'
Usage: check_regression.sh [--bless | --check-host | --help] [criterion args...]

  (no mode)    run the benches, compare `new` against `committed`, fail on a measured slowdown
               above the threshold; benches under 1 ms are informational and never fail
  --bless      run the benches on the reference host and copy every `new` measurement over
               `committed` in place, listing what it updated and on which host. Review the
               result with `git diff`, revert it with `git checkout -- <baselines path>`
  --check-host refuse (non-zero, naming expected/found CPU) unless this is the reference host;
               the CI bench job runs this before comparing
  --help       this text

Any other argument is passed through to Criterion (for example `--noplot`).
EOF
}

# The probe must never be able to take the script down before `require_reference_host` has printed its
# refusal: a guard that dies of a shell error instead of saying "expected X / found Y" is not a guard,
# and `--check-host`, `compare` and `--bless` all depend on that message. So every external command
# here carries its own `|| true`, and the fallback is applied to an EMPTY result as well, not only to a
# non-zero exit: the worst case is "could not read the model", then the refusal naming it as unknown.
host_cpu_model() {
  local model=""
  if command -v lscpu >/dev/null 2>&1; then
    # `|| true` covers both a non-zero `lscpu` and the SIGPIPE `head` gives it (pipefail would
    # otherwise abort here before /proc/cpuinfo is ever tried).
    model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -1 || true)"
  fi
  if [ -z "$model" ] && [ -r /proc/cpuinfo ]; then
    model="$(sed -n 's/^model name[[:space:]]*:[[:space:]]*//p' /proc/cpuinfo 2>/dev/null | head -1 || true)"
  fi
  printf '%s\n' "$model"
}

host_cpu_count() {
  local cpus=""
  cpus="$(nproc 2>/dev/null || true)"
  if [ -z "$cpus" ]; then
    cpus="$(getconf _NPROCESSORS_ONLN 2>/dev/null || true)"
  fi
  printf '%s\n' "$cpus"
}

# One implementation, three entry points: `compare` and `bless` both call it, and `--check-host`
# exposes it to the CI job so the job can refuse before spending bench minutes.
require_reference_host() {
  local model cpus
  model="$(host_cpu_model)"
  cpus="$(host_cpu_count)"
  if [[ "$model" == *"$REFERENCE_CPU_MATCH"* ]] && [ "${cpus:-}" = "$REFERENCE_CPUS" ]; then
    echo "Host: ${model:-unknown}, ${cpus:-unknown} CPUs (the reference host for these baselines)."
    return 0
  fi
  cat >&2 <<EOF
REFUSING TO COMPARE ON THIS HOST.

  expected: $REFERENCE_CPU_MODEL with $REFERENCE_CPUS CPUs (the reference host)
  found:    ${model:-unknown} with ${cpus:-unknown} CPUs

The committed baseline is an ABSOLUTE time measured on the reference host, and Criterion compares
absolutes: on another CPU class every bench shifts together and the number would look like a
regression in the code (or hide one). This is a "baseline not comparable here" red, not a code
regression. Run it on the reference host, or -- to move the reference -- run \`--bless\` there and
update REFERENCE_CPU_MATCH/REFERENCE_CPU_MODEL/REFERENCE_CPUS in this script in the same change.
EOF
  exit 1
}

# The committed baseline is an absolute time, so comparing on a loaded host measures the host, not the
# code. This is read-only: it reads the 1-minute load average and the CPU count and refuses when the
# load per CPU exceeds the limit. `--bless` uses the same guard, because blessing on a busy host bakes
# a bad number into the baseline.
require_quiet_host() {
  local loadavg_file limit limit_source load1 cpus load_per_cpu
  local max_ns ns f max_ms
  loadavg_file="${LOADAVG_FILE:-/proc/loadavg}"
  if [ -n "${LOAD_PER_CPU_MAX:-}" ]; then
    limit="${LOAD_PER_CPU_MAX}"
    limit_source="from LOAD_PER_CPU_MAX"
  else
    # Default derived from the committed baselines: a bench that already runs for hundreds of
    # milliseconds is sensitive to ordinary host noise, so it needs a stricter quiet-host limit
    # than a microsecond bench (which the 1 ms scale rule already keeps informational). Read the
    # mean point estimate (ns) the same way mean_ms() does; fall back to 0.5 if nothing is readable.
    max_ns=""
    for f in "$BASE_SRC"/*/committed/estimates.json; do
      [ -f "$f" ] || continue
      ns="$(tr ',' '\n' <"$f" 2>/dev/null | awk '
        /"mean":/ { in_mean = 1 }
        in_mean && /"point_estimate"/ {
          s = $0; sub(/.*"point_estimate"[[:space:]]*:[[:space:]]*/, "", s); sub(/[^0-9.eE+-].*/, "", s)
          if (s ~ /^[0-9]+([.][0-9]+)?([eE][+-]?[0-9]+)?$/) print s
          exit
        }
      ' 2>/dev/null)" || ns=""
      if [ -n "$ns" ]; then
        if [ -z "$max_ns" ]; then
          max_ns="$ns"
        else
          _prev_max_ns="$max_ns"
          if ! max_ns="$(awk -v a="$_prev_max_ns" -v b="$ns" 'BEGIN { print (b + 0 > a + 0) ? b : a }')"; then
            max_ns="$_prev_max_ns"
          elif [ -z "$max_ns" ]; then
            max_ns="$_prev_max_ns"
          fi
        fi
      fi
    done
    if [ -z "$max_ns" ]; then
      limit="0.5"
      limit_source="baselines unreadable, default 0.5"
    else
      max_ms="$(awk -v ns="$max_ns" 'BEGIN { printf "%.3f", ns / 1000000 }')"
      if awk -v ns="$max_ns" 'BEGIN { exit (ns + 0 >= 100000000) ? 0 : 1 }'; then
        limit="0.1"
      else
        limit="0.5"
      fi
      limit_source="slowest committed baseline ${max_ms} ms"
    fi
  fi
  load1=""
  if [ -r "$loadavg_file" ]; then
    load1="$(awk 'NR==1 { print $1; exit }' "$loadavg_file" 2>/dev/null || true)"
  fi
  cpus="$(host_cpu_count)"

  # Compute load per CPU with awk (the only arithmetic dependency this script uses). An empty or
  # non-numeric input yields no result, which the check below treats as a refusal.
  load_per_cpu=""
  if [ -n "$load1" ] && [ -n "$cpus" ]; then
    load_per_cpu="$(awk -v lavg="$load1" -v cpus="$cpus" 'BEGIN {
      if (lavg ~ /^-?[0-9]+([.][0-9]+)?$/ && cpus ~ /^[0-9]+$/ && cpus + 0 > 0)
        printf "%.4f", lavg / cpus
    }' 2>/dev/null || true)"
  fi

  if [ -z "$load_per_cpu" ]; then
    cat >&2 <<EOF
REFUSING TO COMPARE ON THIS HOST.

  1-minute load: ${load1:-unknown} (${loadavg_file})
  CPUs:          ${cpus:-unknown}
  load per CPU:  unknown
  limit:         ${limit} load per CPU

The committed baseline is an absolute time measured on a quiet reference host, so the comparison is
not meaningful right now: the load average could not be read from ${loadavg_file} (CPUs:
${cpus:-unknown}). Point LOADAVG_FILE at a readable file with a real load average, or fix why
${loadavg_file} and the CPU count are unreadable.
EOF
    exit 1
  fi

  if awk -v v="$load_per_cpu" -v limit="$limit" 'BEGIN { exit (v + 0 > limit + 0) ? 0 : 1 }'; then
    cat >&2 <<EOF
REFUSING TO COMPARE ON THIS HOST.

  1-minute load: ${load1} (${loadavg_file})
  CPUs:          ${cpus}
  load per CPU:  ${load_per_cpu} (limit ${limit})

The committed baseline is an absolute time measured on a quiet reference host, so the comparison is
not meaningful right now: the number would reflect the current host load, not the code. Quiet the
machine, or raise LOAD_PER_CPU_MAX deliberately for this run.
EOF
    exit 1
  fi

  echo "Host load: ${load1} (1-minute), ${cpus} CPUs, ${load_per_cpu} per CPU (limit ${limit}, ${limit_source})."
}

MODE=compare
CRITERION_ARGS=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --bless) MODE=bless ;;
    --check-host) MODE=check-host ;;
    -h | --help | help)
      usage
      exit 0
      ;;
    *)
      CRITERION_ARGS+=("$1")
      ;;
  esac
  shift
done

if [ "$MODE" = "check-host" ]; then
  require_reference_host
  echo "OK: the reference host, so the committed baselines are comparable here."
  exit 0
fi

if [ ! -d "$BASE_SRC" ] && [ "$MODE" != "bless" ]; then
  echo "Missing committed baseline at $BASE_SRC" >&2
  exit 1
fi

mapfile -t BENCHES < <(
  grep -oE 'bench_function\("[^"]+"' "$BENCH_SRC" | sed -E 's/.*"([^"]+)"$/\1/'
)
if [ "${#BENCHES[@]}" -eq 0 ]; then
  echo "No bench_function declarations found in $BENCH_SRC" >&2
  exit 1
fi

if [ "$MODE" != "bless" ]; then
  missing=0
  for bench_id in "${BENCHES[@]}"; do
    dir="${bench_id//\//_}"
    if [ ! -f "$BASE_SRC/$dir/committed/estimates.json" ]; then
      echo "Missing committed baseline for '$bench_id' at $BASE_SRC/$dir/committed" >&2
      missing=1
    fi
  done
  if [ "$missing" -ne 0 ]; then
    exit 1
  fi
fi

mkdir -p "$BASE_DST"

# `--bless` is the scripted replacement for the manual copy this used to need: run the benches once
# on the reference host, then copy each `new` measurement over `committed` and say which ones moved.
# It is deliberately not a way to make a red run green: it re-measures, it does not compare.
#
# The copy happens IN PLACE and that is the whole mechanism. Git is the backup: `git diff` reviews
# what moved and `git checkout -- <baselines path>` puts it back, both already reliable. A staging
# tree, a rename and a retained copy of the old baseline were a second, weaker implementation of
# that -- each one brought its own failure mode (a stale backup directory, a cleanup that fails
# after the baseline is already good, permissions inherited from the scratch directory) without
# making the re-pin safer than the git command printed below.
if [ "$MODE" = "bless" ]; then
  BLESS_RECOVERY="git checkout -- src-tauri/crates/cam-geom/benches/baselines"
  require_reference_host
  require_quiet_host
  echo "Blessing (re-pinning) the committed baseline for cam-geom/$BENCH:"
  echo "  from: $BASE_DST/<bench>/new"
  echo "  to:   $BASE_SRC/<bench>/committed"
  echo "  host: $(host_cpu_model), $(host_cpu_count) CPUs"
  echo "  threshold is not involved: --bless measures, it does not compare."

  cd "$WORKSPACE_ROOT"
  # A measurement counts only if THIS run wrote it. Extra arguments are passed through to Criterion,
  # so a filter can skip a declared bench and leave an earlier measurement waiting; existence alone
  # would copy that stale file into the committed baseline. The run's start time is the proof,
  # without a marker file, a cleanup step or a backup tree.
  BLESS_STARTED_AT="@$(LC_ALL=C date +%s.%N)"
  cargo bench -p "$CRATE" --bench "$BENCH" -- --noplot "${CRITERION_ARGS[@]}"

  mean_ms() { # estimates.json -> mean point estimate in ms, "?" if unreadable
    tr ',' '\n' <"$1" 2>/dev/null | awk '
      /"mean":/ { in_mean = 1 }
      in_mean && /"point_estimate"/ {
        s = $0; sub(/.*"point_estimate"[[:space:]]*:[[:space:]]*/, "", s); sub(/[^0-9.eE+-].*/, "", s)
        printf "%.3f", s / 1000000; found = 1; exit
      }
      END { if (!found) printf "?" }
    '
  }

  missing=0
  for bench_id in "${BENCHES[@]}"; do
    dir="${bench_id//\//_}"
    fresh="$BASE_DST/$dir/new/estimates.json"
    if [ ! -f "$fresh" ] ||
       [ -z "$(find "$fresh" -newermt "$BLESS_STARTED_AT" -print -quit 2>/dev/null)" ]; then
      echo "Missing fresh measurement for '$bench_id' at $BASE_DST/$dir/new (not written by this run)" >&2
      missing=1
    fi
  done
  if [ "$missing" -ne 0 ]; then
    echo "Nothing was copied: the committed baseline is unchanged." >&2
    exit 1
  fi

  bless_fail() { # what
    echo "" >&2
    echo "Bless FAILED: $1" >&2
    echo "The copy happens in place, so the committed baseline may now be partially updated." >&2
    echo "Revert it from the repo root with:" >&2
    echo "  $BLESS_RECOVERY" >&2
    exit 1
  }

  UPDATED=""
  for bench_id in "${BENCHES[@]}"; do
    dir="${bench_id//\//_}"
    mkdir -p "$BASE_SRC/$dir/committed" ||
      bless_fail "creating the committed directory for '$bench_id'"
    cp -a "$BASE_DST/$dir/new/." "$BASE_SRC/$dir/committed/" ||
      bless_fail "copying the fresh measurement for '$bench_id'"
    UPDATED="${UPDATED}  $bench_id: $(mean_ms "$BASE_DST/$dir/new/estimates.json") ms -> $BASE_SRC/$dir/committed"$'\n'
  done

  echo ""
  echo "Updated baselines (host: $(host_cpu_model), $(host_cpu_count) CPUs):"
  printf '%s' "$UPDATED"
  echo ""
  echo "The new baseline is copied in place and is NOT committed yet. Review it with:"
  echo "  git diff"
  echo "Revert it (back to the committed baseline) with:"
  echo "  $BLESS_RECOVERY"
  echo ""
  echo "OK: ${#BENCHES[@]} baselines re-pinned on $(host_cpu_model), $(host_cpu_count) CPUs."
  exit 0
fi

require_reference_host
require_quiet_host

# Restore committed criterion baseline data so --baseline committed can compare against it.
cp -a "$BASE_SRC"/. "$BASE_DST"/

echo "Comparing cam-geom/$BENCH against committed baseline:"
echo "  baseline: $BASE_SRC"
echo "  target:   $BASE_DST"
echo "  benches:  ${BENCHES[*]}"
echo "  threshold: +${THRESHOLD_PCT}% relative slowdown (parsed from the Criterion change interval),"
echo "             benches measured under ${INFORMATIVE_MAX_MS} ms are informational and do not decide it"

LOG="$(mktemp "${TMPDIR:-/tmp}/cam-geom-bench-regression.XXXXXX.log")"
trap 'rm -f "$LOG"' EXIT

cd "$WORKSPACE_ROOT"
set +e
cargo bench -p "$CRATE" --bench "$BENCH" -- \
  --baseline committed \
  --noplot \
  "${CRITERION_ARGS[@]}" 2>&1 | tee "$LOG"
status=${PIPESTATUS[0]}
set -e

if [ "$status" -ne 0 ]; then
  echo "cargo bench failed with exit code $status" >&2
  exit "$status"
fi

parse_status=0
PARSED="$(awk -v thr="$THRESHOLD_PCT" -v info_ms="$INFORMATIVE_MAX_MS" '
  function is_number(value) { return value ~ /^[+-]?[0-9]+([.][0-9]+)?$/ }
  # `time: [low mid high]` carries the unit on each value; convert the mid to ms to decide the scale.
  function to_ms(value, unit,   v) {
    if (!is_number(value)) return -1
    v = value + 0
    if (unit == "ns") return v / 1000000
    if (unit == "µs" || unit == "μs" || unit == "us") return v / 1000
    if (unit == "ms") return v
    if (unit == "s") return v * 1000
    return -1
  }
  # A result is complete only when both the measured time and a numeric change mid were read. Every
  # other shape is emitted as an explicit B (bad) record instead of being silently treated as zero,
  # which is what made a missing `time:` or an empty mid read as "informational, no regression".
  BEGIN { time_ms = -1 }
  /^[A-Za-z0-9_]+\/[A-Za-z0-9_]+( |$)/ { id = $1; time_ms = -1 }
  /time:[[:space:]]*\[/ {
    s = $0; sub(/.*time:[[:space:]]*\[/, "", s); sub(/\].*/, "", s)
    # The interval prints the unit after each value: `low unit mid unit high unit`, so the mid is
    # the third token and its unit the fourth.
    split(s, v, " ")
    time_ms = to_ms(v[3], v[4])
  }
  /change: \[/ {
    s = $0; sub(/.*change: \[/, "", s); sub(/\].*/, "", s)
    split(s, b, " "); mid = b[2]; sub(/%$/, "", mid)
    if (time_ms < 0) {
      printf "B|%s|time|%s\n", id, s
    } else if (!is_number(mid)) {
      printf "B|%s|mid|%s\n", id, s
    } else if (time_ms < info_ms) {
      printf "R|%s|%.6f|%s|%s|info\n", id, time_ms, s, mid
    } else if (mid + 0 > thr) {
      printf "R|%s|%.6f|%s|%s|block\n", id, time_ms, s, mid
    } else {
      printf "R|%s|%.6f|%s|%s|ok\n", id, time_ms, s, mid
    }
    id = ""; time_ms = -1
  }
' "$LOG")" || parse_status=$?

# The invariant: one complete result per declared `bench_function`, and no unreadable line. Count and
# names are checked against BENCHES, so a filtered or truncated run, a missing `time:` and a bad
# change value all fail naming the bench. "Could not compare" is never reported as "no regression".
declare -A SEEN=()
RESULTS=0
INFORMATIONAL=""
BLOCKING=""
PROBLEMS=""

while IFS='|' read -r kind f1 f2 f3 f4 f5; do
  case "$kind" in
    B)
      case "$f2" in
        time)
          PROBLEMS+="  [blocking] $f1 change: [$f3] (no \`time:\` line to read the scale from)"$'\n'
          ;;
        mid)
          PROBLEMS+="  [unreadable] $f1 change: [$f3] (change value is not a number)"$'\n'
          ;;
        *)
          PROBLEMS+="  [unreadable] $f1 change: [$f3]"$'\n'
          ;;
      esac
      ;;
    R)
      RESULTS=$((RESULTS + 1))
      SEEN["$f1"]=$(( ${SEEN["$f1"]:-0} + 1 ))
      case "$f5" in
        info) INFORMATIONAL+="  [informational] $f1 ($f2 ms) change: [$f3]"$'\n' ;;
        block) BLOCKING+="  [blocking] $f1 ($f2 ms) change: [$f3]"$'\n' ;;
      esac
      ;;
  esac
done <<<"$PARSED"

if [ "$RESULTS" -ne "${#BENCHES[@]}" ]; then
  PROBLEMS+="  expected ${#BENCHES[@]} complete bench results, parsed $RESULTS"$'\n'
fi
for bench_id in "${BENCHES[@]}"; do
  seen=${SEEN["$bench_id"]:-0}
  if [ "$seen" -eq 0 ]; then
    PROBLEMS+="  [missing] no result for '$bench_id'"$'\n'
  elif [ "$seen" -gt 1 ]; then
    PROBLEMS+="  [duplicate] $seen results for '$bench_id'"$'\n'
  fi
done

if [ "${parse_status:-0}" -ne 0 ] || [ -n "$PROBLEMS" ] || [ -n "$BLOCKING" ]; then
  if [ "${parse_status:-0}" -ne 0 ] && [ -z "$PROBLEMS" ] && [ -z "$BLOCKING" ]; then
    PROBLEMS="  the Criterion output could not be parsed"$'\n'
  fi
  echo "" >&2
  if [ -n "$PROBLEMS" ]; then
    echo "UNPARSEABLE OR INCOMPLETE bench output vs $BASE_SRC:" >&2
    printf '%s' "$PROBLEMS" >&2
  fi
  if [ -n "$BLOCKING" ]; then
    echo "REGRESSION vs $BASE_SRC, threshold +${THRESHOLD_PCT}%:" >&2
    printf '%s' "$BLOCKING" >&2
  fi
  exit 1
fi

echo ""
if [ -n "$INFORMATIONAL" ]; then
  echo "Informational: measured under ${INFORMATIVE_MAX_MS} ms, so printed but not deciding the gate:"
  printf '%s' "$INFORMATIONAL"
  echo ""
fi
echo "OK: ${#BENCHES[@]} cam-geom benches compared against $BASE_SRC, none regressed above +${THRESHOLD_PCT}%"
echo "    (benches measured under ${INFORMATIVE_MAX_MS} ms are informational and never fail the gate)."
