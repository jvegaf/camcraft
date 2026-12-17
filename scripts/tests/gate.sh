#!/usr/bin/env bash
# The gate answers "may this tree hold work": a linked worktree needs a claim, and the primary tree
# must not be carrying the work itself.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"
build_repo

# Fake corpus harnesses, planted only in the trees that run the gate. The real parity run measures the
# whole corpus and the real baseline needs FlatCAM, so neither belongs in a fixture. They are ignored
# through core.excludesFile so the primary tree stays clean: check-worktree --gate refuses any
# untracked file.
printf 'scripts/parity/run.sh\nscripts/baseline/run.sh\n' >"$WORK/excludes"
git -C "$MAIN" config core.excludesFile "$WORK/excludes"
plant_corpus_stubs() {
  local dir=$1
  mkdir -p "$dir/scripts/parity" "$dir/scripts/baseline"
  cat >"$dir/scripts/parity/run.sh" <<'STUB'
#!/usr/bin/env bash
echo "stub parity harness ran"
exit "${PARITY_STUB_EXIT:-0}"
STUB
  cat >"$dir/scripts/baseline/run.sh" <<'STUB'
#!/usr/bin/env bash
echo "stub baseline harness ran"
: >"${BASELINE_STUB_MARK:-baseline-stub-ran}"
exit "${BASELINE_STUB_EXIT:-0}"
STUB
  chmod +x "$dir/scripts/parity/run.sh" "$dir/scripts/baseline/run.sh"
}
plant_corpus_stubs "$MAIN"
plant_corpus_stubs "$WORK/wt102"

echo "== check-worktree: one claim per worktree =="
run_in "$WORK/wt102" env PI_AGENT_ID=t PI_SESSION_ID=t ./scripts/claim-task.sh 102 >/dev/null 2>&1
expect_ok "a claimed worktree passes" run_in "$WORK/wt102" ./scripts/check-worktree.sh
expect_fail "the primary tree is refused" run_in "$MAIN" ./scripts/check-worktree.sh
expect_fail "an unclaimed worktree is refused" run_in "$WORK/wt101" ./scripts/check-worktree.sh
expect_contains "the refusal says how to claim" "$WORK/err" "claim"

echo "== --gate: usable inside check.sh =="
expect_ok "--gate passes on a clean primary tree" run_in "$MAIN" ./scripts/check-worktree.sh --gate
expect_fail "--gate still refuses the plain call's primary-tree answer" \
  run_in "$MAIN" ./scripts/check-worktree.sh
expect_ok "--gate passes in a claimed worktree" run_in "$WORK/wt102" ./scripts/check-worktree.sh --gate
expect_fail "--gate fails in an unclaimed worktree" run_in "$WORK/wt101" ./scripts/check-worktree.sh --gate

echo "== the gate runs the claim check =="
export CARGO_STUB_LOG="$WORK/cargo.log"
expect_fail "the gate fails in an unclaimed worktree" run_in "$WORK/wt101" ./scripts/check.sh
expect_contains "the gate's refusal is the claim check" "$WORK/err" "claim"
expect_ok "the gate passes in a claimed worktree" run_in "$WORK/wt102" ./scripts/check.sh
expect_ok "the gate passes on a clean primary tree" run_in "$MAIN" ./scripts/check.sh
# El gate de deuda corre dentro de `check.sh`, no sólo en su propio arnés: si la línea se cae del gate
# principal, un marcador sin fila deja de fallar para todo el mundo y nada lo nota.
expect_contains "the gate runs the debt registry step" "$WORK/out" "== debts =="
expect_contains "the debt registry gate is green on the fixture" "$WORK/out" "debts ok: 0 row(s)"

# El paso de Rust del gate tiene que correr el workspace entero. Sin `--workspace`, `cargo test` mira
# sólo el paquete raíz: dos binarios de test de 141 y un verde que no dice lo que su nombre dice. El
# `cargo` del fixture es un stub que anota su línea de órdenes, así que la prueba mira qué invocó el
# paso, no lo que el paso promete en un comentario.
echo "== rust: the test step runs the whole workspace =="
: >"$CARGO_STUB_LOG"
mkdir -p "$WORK/wt102/src-tauri"
printf '[package]\nname = "probe"\nversion = "0.0.0"\n' >"$WORK/wt102/src-tauri/Cargo.toml"
expect_ok "the gate runs the Rust test step in a claimed worktree" \
  run_in "$WORK/wt102" ./scripts/check.sh
expect_contains "the Rust test step runs the whole workspace" "$CARGO_STUB_LOG" \
  "cargo test --workspace"
rm -rf "$WORK/wt102/src-tauri"

mkdir -p "$MAIN/crates"
printf 'fn a() {}\n' >"$MAIN/crates/probe.rs"
expect_fail "the gate fails on a primary tree holding a new source file" run_in "$MAIN" ./scripts/check.sh
expect_contains "the refusal names the primary tree" "$WORK/err" "primary tree"
rm -rf "$MAIN/crates"

printf '\n# uncommitted edit\n' >>"$MAIN/justfile"
expect_fail "the gate fails on a primary tree holding a justfile edit" run_in "$MAIN" ./scripts/check.sh
expect_contains "the justfile edit is named" "$WORK/err" "justfile"
git -C "$MAIN" checkout -q -- justfile

git -C "$MAIN" mv odd/tasks/102-gamma.md odd/tasks/102-gamma-renamed.md
expect_fail "the gate fails on a primary tree holding a staged rename" run_in "$MAIN" ./scripts/check.sh
expect_contains "the rename is reported" "$WORK/err" "102-gamma"
git -C "$MAIN" mv odd/tasks/102-gamma-renamed.md odd/tasks/102-gamma.md
expect_ok "the gate passes again once the tree is clean" run_in "$MAIN" ./scripts/check.sh

# A fake harness, planted only where a case needs it. The real one would run the whole suite from
# inside the suite; the fixture's own copy list leaves it out, which is what keeps this terminating.
plant_tooling_stub() {
  local dir=$1
  cat >"$dir/scripts/test-worktree-tooling.sh" <<'STUB'
#!/usr/bin/env bash
echo "stub tooling harness ran"
: >"${TOOLING_STUB_MARK:-tooling-stub-ran}"
exit "${TOOLING_STUB_EXIT:-0}"
STUB
  chmod +x "$dir/scripts/test-worktree-tooling.sh"
}

# The real harness exports the guard, so a case that wants the step to run clears the inherited one.
echo "== tooling: the gate runs the harness when it exists =="
plant_tooling_stub "$WORK/wt102"
expect_ok "the gate runs the harness" \
  run_in "$WORK/wt102" env -u GENTLE_TOOLING_TESTS TOOLING_STUB_MARK="$WORK/tooling-ran" ./scripts/check.sh
expect_contains "the gate prints the tooling step" "$WORK/out" "== tooling =="
expect_contains "the harness actually ran" "$WORK/out" "stub tooling harness ran"

echo "== tooling: the guard skips the step =="
expect_ok "the gate skips the harness under the guard" \
  run_in "$WORK/wt102" env GENTLE_TOOLING_TESTS=0 TOOLING_STUB_MARK="$WORK/tooling-skipped" ./scripts/check.sh
expect_contains "the skip names its reason" "$WORK/out" "skip: GENTLE_TOOLING_TESTS=0"
expect_absent "the guarded harness did not run" "$WORK/tooling-skipped"

echo "== tooling: a failing harness fails the gate =="
expect_fail "the gate fails when the harness fails" \
  run_in "$WORK/wt102" env -u GENTLE_TOOLING_TESTS TOOLING_STUB_EXIT=1 ./scripts/check.sh
expect_contains "the failing harness was the one that ran" "$WORK/out" "stub tooling harness ran"

# La medición del corpus es parte del gate: si el paso se cae de `check.sh`, una regresión de paridad
# deja de verse y nada lo nota. El arnés de paridad del fixture es un stub (arriba), así que la prueba
# mira que el gate lo invocó, no lo que el arnés real mide.
echo "== parity: the gate measures the corpus =="
expect_ok "the gate runs the corpus harness" run_in "$MAIN" ./scripts/check.sh
expect_contains "the gate prints the parity step" "$WORK/out" "== parity =="
expect_contains "the corpus harness ran" "$WORK/out" "stub parity harness ran"

# El baseline es opt-in: necesita un intérprete con FlatCAM, que no está en toda máquina. Sin la
# variable el gate sigue verde y lo dice; con un ejecutable, el paso corre.
echo "== baseline: opt-in through FLATCAM_PYTHON =="
expect_ok "the gate passes without FLATCAM_PYTHON" \
  run_in "$MAIN" env -u FLATCAM_PYTHON BASELINE_STUB_MARK="$WORK/baseline-unset" ./scripts/check.sh
expect_contains "the skip names the variable" "$WORK/out" "skip: FLATCAM_PYTHON"
expect_absent "the baseline did not run without FLATCAM_PYTHON" "$WORK/baseline-unset"

cat >"$WORK/bin/flatcam-python" <<'STUB'
#!/usr/bin/env bash
exit 0
STUB
chmod +x "$WORK/bin/flatcam-python"
expect_ok "the gate runs the baseline when FLATCAM_PYTHON is executable" \
  run_in "$MAIN" env FLATCAM_PYTHON="$WORK/bin/flatcam-python" BASELINE_STUB_MARK="$WORK/baseline-set" ./scripts/check.sh
expect_contains "the baseline harness ran" "$WORK/out" "stub baseline harness ran"

summary
