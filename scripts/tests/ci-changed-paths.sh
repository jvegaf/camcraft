#!/usr/bin/env bash
# Behaviour tests for `scripts/ci-changed-paths.sh`, the decision the `changes` job of
# `.github/workflows/ci.yml` makes: does this change set touch a Rust input, or can the Rust shards be
# skipped?
#
# The script's whole value is that it fails open (task 126 S5): every case where the changed set
# cannot be determined has to print `rust=true` and say why, because a decision that guesses "nothing
# changed" would report a green that verified nothing and nobody would notice. So every fail-open case
# gets its own reproduction here — no base, the all-zero placeholder, a base that is not in the clone,
# a shallow clone, an unreachable head, a directory that is not a git repository — and the assertion
# is on the verdict (`rust=`, `reason=`), not on the script's prose.
#
# It follows the convention of `scripts/tests/*.sh`: `common.sh` supplies the assertions and the
# `mktemp -d` work directory, `scripts/test-worktree-tooling.sh` picks the file up because it runs
# every `scripts/tests/*.sh`, and nothing is ever written inside the repository.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

SCRIPT="$REPO_ROOT/scripts/ci-changed-paths.sh"
# A caller's exported git environment (a hook, a nested checkout) would point these throwaway
# repositories at somebody else's tree.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_COMMON_DIR GIT_PREFIX

if [ ! -f "$SCRIPT" ]; then
  fail "the decision script is missing: $SCRIPT"
  summary
  exit 1
fi

git_fixture() { # dir
  git -C "$1" init -q
  git -C "$1" -c user.email=t@t -c user.name=t commit -q --allow-empty -m init
}

commit_files() { # dir path...
  local dir=$1
  shift
  local path
  for path in "$@"; do
    mkdir -p "$(dirname "$dir/$path")"
    printf 'x\n' >"$dir/$path"
  done
  git -C "$dir" add -A
  git -C "$dir" -c user.email=t@t -c user.name=t commit -qm "add $*"
  git -C "$dir" rev-parse HEAD
}

# A commit that deletes paths it already had. The deletion is recorded in the index and the commit;
# the blob stays in history, so nothing is lost and no working-tree file has to be removed by force.
commit_deletion() { # dir path...
  local dir=$1
  shift
  local path
  for path in "$@"; do
    git -C "$dir" update-index --force-remove "$path"
  done
  git -C "$dir" -c user.email=t@t -c user.name=t commit -qm "remove $*"
  git -C "$dir" rev-parse HEAD
}

# The decision is read from two machine lines so a wording change in the prose does not break the
# test, and the exit code is always 0: a decision that cannot be made is not a failure of the job, it
# is "run everything".
decide() { # dir args...
  local dir=$1
  shift
  ( cd "$dir" && env -u BASE_SHA -u HEAD_SHA -u GITHUB_OUTPUT \
      bash "$SCRIPT" "$@" ) >"$WORK/out" 2>"$WORK/err"
  echo $? >"$WORK/status"
}

expect_verdict() { # label want_rust want_reason
  local label=$1 want_rust=$2 want_reason=$3 got_rust got_reason got_status
  got_status=$(cat "$WORK/status")
  got_rust=$(sed -n 's/^rust=//p' "$WORK/out" | tail -1)
  got_reason=$(sed -n 's/^reason=//p' "$WORK/out" | tail -1)
  if [ "$got_status" != "0" ]; then
    fail "$label (expected exit 0, got $got_status)"
    sed 's/^/      /' "$WORK/err" >&2
    return
  fi
  if [ "$got_rust" = "$want_rust" ] && [ "$got_reason" = "$want_reason" ]; then
    pass "$label (rust=$want_rust reason=$want_reason)"
  else
    fail "$label (expected rust=$want_rust reason=$want_reason, got rust=${got_rust:-<none>} reason=${got_reason:-<none>})"
    sed 's/^/      /' "$WORK/out" >&2
  fi
}

expect_fail_open() { # label want_reason
  expect_verdict "$1" true "$2"
  if grep -Fq "run everything" "$WORK/out"; then
    pass "$1 says it is running everything"
  else
    fail "$1 does not say it is running everything"
    sed 's/^/      /' "$WORK/out" >&2
  fi
}

# A repository with a base commit and a second commit, so the diff has something to say.
REPO="$WORK/repo"
mkdir -p "$REPO"
git_fixture "$REPO"
BASE=$(git -C "$REPO" rev-parse HEAD)
HEAD=$(commit_files "$REPO" src/App.svelte package.json)

echo "== sin cambios de Rust, no se corre Rust =="
decide "$REPO" --base "$BASE" --head "$HEAD"
expect_verdict "a frontend-only change does not trigger Rust" false no-rust-input
if grep -Fq "run everything" "$WORK/out"; then
  fail "a determinable frontend-only change must not claim it is running everything"
else
  pass "a determinable frontend-only change does not claim to run everything"
fi

echo "== cada entrada de la lista de paths de Rust lo dispara =="
for path in Cargo.toml Cargo.lock src-tauri/src/lib.rs fixtures/corpus/board.kicad_pcb \
  scripts/check.sh .github/workflows/ci.yml justfile .cargo/config.toml rust-toolchain.toml; do
  repo="$WORK/one-$(echo "$path" | tr '/.' '__')"
  mkdir -p "$repo"
  git_fixture "$repo"
  base=$(git -C "$repo" rev-parse HEAD)
  head=$(commit_files "$repo" "$path")
  decide "$repo" --base "$base" --head "$head"
  expect_verdict "«$path» triggers the Rust suite" true rust-input-changed
  if grep -Fq "rust input changed: $path" "$WORK/out"; then
    pass "the decision names the triggering path «$path»"
  else
    fail "the decision does not name the triggering path «$path»"
    sed 's/^/      /' "$WORK/out" >&2
  fi
done

echo "== un cambio vacío no corre nada =="
decide "$REPO" --base "$BASE" --head "$BASE"
expect_verdict "an empty diff needs no suite" false no-changes

# Un fuente de Rust **borrado** sigue siendo un cambio de Rust: el diff tiene que nombrarlo, o la
# desaparición de un crate pasaría sin que corra un solo test.
echo "== borrar un fuente de Rust también dispara la suite =="
DELETED="$WORK/deleted"
mkdir -p "$DELETED"
git_fixture "$DELETED"
deleted_base=$(commit_files "$DELETED" src-tauri/src/lib.rs)
deleted_head=$(commit_deletion "$DELETED" src-tauri/src/lib.rs)
decide "$DELETED" --base "$deleted_base" --head "$deleted_head"
expect_verdict "deleting a Rust source triggers the Rust suite" true rust-input-changed
if grep -Fq "rust input changed: src-tauri/src/lib.rs" "$WORK/out"; then
  pass "the decision names the deleted Rust source"
else
  fail "the decision does not name the deleted Rust source"
  sed 's/^/      /' "$WORK/out" >&2
fi

# El prefijo no es el directorio: `src-tauriX/a` no es un input de Rust, y tratarlo como uno sería el
# error opuesto, correr Rust por cualquier cosa que empiece igual.
echo "== un path que sólo comparte prefijo no dispara la suite =="
PREFIX="$WORK/prefix"
mkdir -p "$PREFIX"
git_fixture "$PREFIX"
prefix_base=$(git -C "$PREFIX" rev-parse HEAD)
prefix_head=$(commit_files "$PREFIX" src-tauriX/a)
decide "$PREFIX" --base "$prefix_base" --head "$prefix_head"
expect_verdict "a path that only shares the src-tauri prefix does not trigger Rust" \
  false no-rust-input

echo "== falla abierto: sin base, corre todo =="
# `workflow_dispatch` has no `before` and no `pull_request`, so the base arrives empty.
( cd "$REPO" && env -u BASE_SHA -u HEAD_SHA -u GITHUB_OUTPUT bash "$SCRIPT" ) >"$WORK/out" 2>"$WORK/err"
echo $? >"$WORK/status"
expect_fail_open "no base at all" no-base

# `github.event.before` is the all-zero placeholder for a new branch or a force push.
decide "$REPO" --base "0000000000000000000000000000000000000000" --head "$HEAD"
expect_fail_open "the all-zero before placeholder" zero-base

decide "$REPO" --base "no-such-ref" --head "$HEAD"
expect_fail_open "a base ref that does not exist" unreachable-base

# A commit from an unrelated clone: the force-push / rewritten-history case.
OTHER="$WORK/other"
mkdir -p "$OTHER"
git_fixture "$OTHER"
FOREIGN=$(commit_files "$OTHER" src-tauri/src/lib.rs)
decide "$REPO" --base "$FOREIGN" --head "$HEAD"
expect_fail_open "a base commit that is not in this clone" unreachable-base

decide "$REPO" --base "$BASE" --head "no-such-head"
expect_fail_open "a head that is not in this clone" unreachable-head

# A shallow clone whose base and head both resolve: without the guard the diff is empty and the Rust
# suite would be skipped on every job, which is exactly the silent green S5 forbids.
SHALLOW="$WORK/shallow"
git clone -q --depth 1 "file://$REPO" "$SHALLOW"
SHALLOW_HEAD=$(git -C "$SHALLOW" rev-parse HEAD)
decide "$SHALLOW" --base "$SHALLOW_HEAD" --head "$SHALLOW_HEAD"
expect_fail_open "a shallow clone" shallow-clone

mkdir -p "$WORK/not-a-repo"
decide "$WORK/not-a-repo" --base "$BASE" --head "$HEAD"
expect_fail_open "a directory that is not a git repository" not-a-git-repo

echo "== la decisión llega al job por GITHUB_OUTPUT =="
OUT="$WORK/github-output"
: >"$OUT"
( cd "$REPO" && env -u BASE_SHA -u HEAD_SHA GITHUB_OUTPUT="$OUT" bash "$SCRIPT" \
    --base "$BASE" --head "$HEAD" ) >"$WORK/out" 2>"$WORK/err"
echo $? >"$WORK/status"
if grep -Fxq "rust=false" "$OUT" && grep -Fxq "reason=no-rust-input" "$OUT"; then
  pass "the verdict is written to GITHUB_OUTPUT as job outputs"
else
  fail "GITHUB_OUTPUT does not carry rust=/reason="
  sed 's/^/      /' "$OUT" >&2
fi

summary
