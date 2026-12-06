#!/usr/bin/env bash
# Compare the cam-ops toolpath benches against the committed Criterion baseline, or re-pin that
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
#                                       `new` measurement over `committed`, listing what it updated
#   check_regression.sh --check-host    refuse (non-zero, naming expected/found CPU) unless this is
#                                       the reference host; run by the CI bench job before comparing
#   check_regression.sh --help          this text
#
# Any other argument is passed through to Criterion (for example `--noplot`).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE="cam-ops"
BENCH="toolpaths"
# Repo root: benches -> cam-ops -> crates -> src-tauri -> repo.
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
# baselines:
#   ops/drill_6_holes                 0.7 µs    +10,2 %   −4,1 %   +16,3 %
#   ops/ncc_index_naive_aabb          104 µs    −17,4 %     —      +18,0 %
#   ops/ncc_unite_corpus_large_plate  509 ms    −55,0 %   −55,0 %     —
# The microsecond benches move ±18 % between runs of the same binary, so any 10 % threshold makes
# them flap against any baseline: the red would report host noise, not a code regression. The 509 ms
# bench has ±1 % dispersion and is stable, so it stays blocking. An informational bench still prints
# its `change:` line, so a human who dispatches `bench` sees the number.
INFORMATIVE_MAX_MS=1

usage() {
  cat <<'EOF'
Usage: check_regression.sh [--bless | --check-host | --help] [criterion args...]

  (no mode)    run the benches, compare `new` against `committed`, fail on a measured slowdown
               above the threshold; benches under 1 ms are informational and never fail
  --bless      run the benches on the reference host and copy every `new` measurement over
               `committed`, listing what it updated and on which host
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
if [ "$MODE" = "bless" ]; then
  require_reference_host
  echo "Blessing (re-pinning) the committed baseline for cam-ops/$BENCH:"
  echo "  from: $BASE_DST/<bench>/new"
  echo "  to:   $BASE_SRC/<bench>/committed"
  echo "  host: $(host_cpu_model), $(host_cpu_count) CPUs"
  echo "  threshold is not involved: --bless measures, it does not compare."

  cd "$WORKSPACE_ROOT"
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
    if [ ! -f "$BASE_DST/$dir/new/estimates.json" ]; then
      echo "Missing fresh measurement for '$bench_id' at $BASE_DST/$dir/new" >&2
      missing=1
    fi
  done
  if [ "$missing" -ne 0 ]; then
    echo "Nothing was copied: the committed baseline is unchanged." >&2
    exit 1
  fi

  # The re-pin has to be atomic in practice. Copying bench by bench into the committed tree leaves a
  # half-updated baseline when one copy fails: some benches then compare against new references and
  # others against old ones, which is a red -- or a green -- nobody can trust. So the whole new tree
  # is built in a staging directory BESIDE the committed one (same filesystem, so the swap below is a
  # rename) and only installed once every copy has succeeded. Application-level atomicity: all the
  # copying, and the check that no bench is missing, happen before the committed path is touched, so
  # a failure there leaves it byte-for-byte as it was and says what failed.
  #
  # What remains is the swap itself: two renames, and between them the committed path momentarily
  # does not exist (microseconds -- `mv` cannot replace a non-empty directory in one step). If the
  # process is killed exactly there, the old tree is intact at "$BASE_SRC.previous.<pid>"; the swap
  # moves it back on a failed second rename and the message names that path if even that fails.
  # Scratch is dot-prefixed and lives beside the baseline, so a `--bless` never writes outside
  # `benches/baselines/` and the EXIT trap removes it on every path out.
  STAGING=""
  BACKUP=""
  bless_scratch_cleanup() {
    if [ -n "$STAGING" ] && [ -d "$STAGING" ]; then
      rm -rf -- "$STAGING"
    fi
  }
  trap bless_scratch_cleanup EXIT

  bless_fail() { # what
    echo "" >&2
    echo "Bless FAILED: $1" >&2
    echo "Nothing was swapped: the committed baseline at $BASE_SRC is unchanged." >&2
    exit 1
  }

  STAGING="$(mktemp -d "$BASE_SRC.incoming.XXXXXX")" ||
    bless_fail "creating the staging tree beside $BASE_SRC"
  if [ -d "$BASE_SRC" ]; then
    cp -a "$BASE_SRC/." "$STAGING/" ||
      bless_fail "copying the committed baseline into the staging tree"
  fi

  UPDATED=""
  for bench_id in "${BENCHES[@]}"; do
    dir="${bench_id//\//_}"
    mkdir -p "$STAGING/$dir/committed" ||
      bless_fail "creating the staging directory for '$bench_id'"
    cp -a "$BASE_DST/$dir/new/." "$STAGING/$dir/committed/" ||
      bless_fail "copying the fresh measurement for '$bench_id'"
    UPDATED="${UPDATED}  $bench_id: $(mean_ms "$STAGING/$dir/committed/estimates.json") ms -> $BASE_SRC/$dir/committed"$'\n'
  done

  # A staging tree that is complete except one bench would otherwise become the committed baseline
  # with a bench silently dropped, so the whole set is checked before the swap.
  for bench_id in "${BENCHES[@]}"; do
    dir="${bench_id//\//_}"
    [ -f "$STAGING/$dir/committed/estimates.json" ] ||
      bless_fail "the staging tree has no fresh measurement for '$bench_id'"
  done

  BACKUP="$BASE_SRC.previous.$$"
  if [ -d "$BASE_SRC" ]; then
    mv "$BASE_SRC" "$BACKUP" || bless_fail "moving the old baseline aside"
  fi
  if ! mv "$STAGING" "$BASE_SRC"; then
    if [ -d "$BACKUP" ] && ! mv "$BACKUP" "$BASE_SRC"; then
      echo "" >&2
      echo "Bless FAILED: installing the staging tree, and the old baseline could not be moved back." >&2
      echo "The previous baseline is intact at $BACKUP; move it back to $BASE_SRC by hand." >&2
      exit 1
    fi
    bless_fail "installing the staging tree at $BASE_SRC"
  fi
  STAGING=""
  if [ -d "$BACKUP" ]; then
    rm -rf -- "$BACKUP"
  fi

  echo ""
  echo "Updated baselines (host: $(host_cpu_model), $(host_cpu_count) CPUs):"
  printf '%s' "$UPDATED"
  echo ""
  echo "OK: ${#BENCHES[@]} baselines re-pinned on $(host_cpu_model), $(host_cpu_count) CPUs."
  exit 0
fi

require_reference_host

# Restore committed criterion baseline data so --baseline committed can compare against it.
cp -a "$BASE_SRC"/. "$BASE_DST"/

echo "Comparing cam-ops/$BENCH against committed baseline:"
echo "  baseline: $BASE_SRC"
echo "  target:   $BASE_DST"
echo "  benches:  ${BENCHES[*]}"
echo "  threshold: +${THRESHOLD_PCT}% relative slowdown (parsed from the Criterion change interval),"
echo "             benches measured under ${INFORMATIVE_MAX_MS} ms are informational and do not decide it"

LOG="$(mktemp "${TMPDIR:-/tmp}/cam-ops-bench-regression.XXXXXX.log")"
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
CHANGES="$(awk -v thr="$THRESHOLD_PCT" -v info_ms="$INFORMATIVE_MAX_MS" '
  # `time: [low mid high]` carries the unit on each value; convert the mid to ms to decide the scale.
  function to_ms(value, unit,   v) {
    v = value + 0
    if (unit == "ns") return v / 1000000
    if (unit == "µs" || unit == "μs" || unit == "us") return v / 1000
    if (unit == "ms") return v
    if (unit == "s") return v * 1000
    return -1
  }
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
    saw_change = 1
    if (time_ms < 0) {
      bad = 1
      printf "  [blocking] %s change: [%s] (no `time:` line to read the scale from)\n", id, s
      next
    }
    if (time_ms < info_ms) {
      printf "  [informational] %s (%g ms) change: [%s]\n", id, time_ms, s
      next
    }
    if (mid + 0 > thr) { bad = 1; printf "  [blocking] %s (%g ms) change: [%s]\n", id, time_ms, s }
  }
  END { if (!saw_change) { print "  no Criterion change line found in " FILENAME; exit 1 }; exit (bad ? 1 : 0) }
' "$LOG")" || parse_status=$?

INFORMATIONAL="$(printf '%s\n' "$CHANGES" | grep -F '  [informational] ' || true)"

if [ "${parse_status:-0}" -ne 0 ]; then
  echo "" >&2
  echo "REGRESSION (or unparseable bench output) vs $BASE_SRC, threshold +${THRESHOLD_PCT}%:" >&2
  printf '%s\n' "$CHANGES" >&2
  exit 1
fi

echo ""
if [ -n "$INFORMATIONAL" ]; then
  echo "Informational: measured under ${INFORMATIVE_MAX_MS} ms, so printed but not deciding the gate:"
  printf '%s\n' "$INFORMATIONAL"
  echo ""
fi
echo "OK: ${#BENCHES[@]} cam-ops benches compared against $BASE_SRC, none regressed above +${THRESHOLD_PCT}%"
echo "    (benches measured under ${INFORMATIVE_MAX_MS} ms are informational and never fail the gate)."
