#!/usr/bin/env bash
# Decide whether the Rust suite has to run for this change set. This is the `changes` job's brain
# (task 126 L2/S5).
#
# It fails OPEN. When the changed set cannot be determined — no base, the all-zero placeholder GitHub
# sends for a new branch or a force push, a base commit that is not in this clone, a shallow clone, an
# unreachable head, a directory that is not a git repository, a diff that errors — it prints
# `rust=true`, says "run everything" and names the reason. The worst outcome of this script is losing
# time, never a green that verified nothing: a decision that guessed "nothing changed" would skip the
# Rust shards and report success for a suite nobody ran.
#
# Contract (stdout):
#   ci-changed-paths: <human explanation, for the job log>
#   rust=true|false
#   reason=<short token>
# With GITHUB_OUTPUT set the last two are appended there, so the job can expose them as outputs.
#
# Usage: scripts/ci-changed-paths.sh [--base <ref>] [--head <ref>]
#   `--base` defaults to $BASE_SHA (empty means "the base is unknown"), `--head` to $HEAD_SHA, then to
#   HEAD. The script reads the repository it runs in, and exits 0 on every verdict, including the
#   fail-open ones.
set -uo pipefail

# The path list that triggers the Rust suite: explicit and generous on purpose, because a missing
# entry here is a silent skip. A directory entry matches the directory itself and everything below it.
# `scripts/**` is here because the shell tooling and its tests live there and the Rust jobs build
# alongside it; `.github/**` because a workflow change must be proven by a run, not assumed.
# `.cargo/**` and `rust-toolchain.toml` are here because both change how Rust builds —the first adds
# flags, registries or a runner config, the second pins which toolchain Cargo uses— and neither
# touches a line of `Cargo.toml`.
RUST_PATHS=(
  Cargo.toml
  Cargo.lock
  src-tauri
  fixtures
  scripts
  .github
  .cargo
  rust-toolchain.toml
  justfile
)

base=${BASE_SHA:-}
head_ref=${HEAD_SHA:-HEAD}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --base | --head)
      if [ "$#" -lt 2 ]; then
        echo "usage: $0 [--base <ref>] [--head <ref>]" >&2
        exit 2
      fi
      if [ "$1" = "--base" ]; then base=$2; else head_ref=$2; fi
      shift 2
      ;;
    *)
      echo "usage: $0 [--base <ref>] [--head <ref>]" >&2
      exit 2
      ;;
  esac
done

finish() { # reason value
  echo "rust=$2"
  echo "reason=$1"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then
    {
      echo "rust=$2"
      echo "reason=$1"
    } >>"$GITHUB_OUTPUT"
  fi
  exit 0
}

run_everything() { # reason detail
  echo "ci-changed-paths: run everything (rust=true): $2"
  finish "$1" true
}

if ! git rev-parse --git-dir >/dev/null 2>&1; then
  run_everything not-a-git-repo "$PWD is not inside a git repository, so there is no diff to read"
fi

# The clone knows its history or it does not. `actions/checkout` with `fetch-depth: 0` is what makes a
# pull-request diff determinable; without it every run would land here and run everything.
if [ "$(git rev-parse --is-shallow-repository 2>/dev/null || echo unknown)" = "true" ]; then
  run_everything shallow-clone "the clone is shallow, so a diff against the base would be a guess"
fi

if [ -z "$base" ]; then
  run_everything no-base "no base commit was given (workflow_dispatch, or an event without a before)"
fi

# GitHub sends 40 zeros as `before` for a branch it has never seen and after a force push.
case "$base" in
  *[!0]*) : ;;
  *0*) run_everything zero-base "the base is the all-zero placeholder GitHub sends for a new branch or a force push" ;;
esac

if ! git rev-parse --verify --quiet "$base^{commit}" >/dev/null 2>&1; then
  run_everything unreachable-base "the base $base is not a commit in this clone (force push, rewritten history, or a ref that was never fetched)"
fi

if ! git rev-parse --verify --quiet "$head_ref^{commit}" >/dev/null 2>&1; then
  run_everything unreachable-head "the head $head_ref is not a commit in this clone"
fi

# El diff se lee UNA sola vez y se decide de esa única lectura. Sondear y después volver a leer deja
# dos oportunidades de desacordarse, y la segunda lectura —en una sustitución de proceso, sin mirar
# su estado— convertía un `git diff` roto en una lista vacía: `no-changes`, `rust=false`, los dos
# shards salteados y un verde sobre un cambio que sí tocaba Rust. Una sola lectura no puede
# contradecirse, y si falla conserva la respuesta fail-open de siempre.
diff_file=$(mktemp "${TMPDIR:-/tmp}/ci-changed-paths.XXXXXX")
trap 'rm -f "$diff_file"' EXIT

if ! git diff --name-only -z "$base" "$head_ref" >"$diff_file"; then
  run_everything diff-failed "git diff $base $head_ref failed, so the changed set is unknown"
fi

paths=()
while IFS= read -r -d '' path; do
  paths+=("$path")
done <"$diff_file"

echo "ci-changed-paths: $base..$head_ref: ${#paths[@]} changed path(s)"

if [ "${#paths[@]}" -eq 0 ]; then
  finish no-changes false
fi

changed_rust=()
for path in "${paths[@]}"; do
  for entry in "${RUST_PATHS[@]}"; do
    case "$path" in
      "$entry" | "$entry"/*)
        changed_rust+=("$path")
        break
        ;;
    esac
  done
done

if [ "${#changed_rust[@]}" -eq 0 ]; then
  echo "ci-changed-paths: none of the changed paths is a Rust input"
  finish no-rust-input false
fi

for path in "${changed_rust[@]}"; do
  echo "ci-changed-paths: rust input changed: $path"
done
finish rust-input-changed true
