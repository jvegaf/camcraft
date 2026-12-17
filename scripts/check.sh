#!/usr/bin/env bash
# Gate principal para el stack Tauri + Svelte + Panda.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== claim =="
./scripts/check-worktree.sh --gate

echo "== docs =="
./scripts/check-docs.sh

echo "== citations =="
./scripts/check-citations.sh
./scripts/check-citations.sh --symbols-strict

echo "== gaps =="
./scripts/check-gaps-states.sh

echo "== debts =="
./scripts/check-debts.sh

echo "== records =="
./scripts/check-records.sh

echo "== tooling =="
if [ ! -f ./scripts/test-worktree-tooling.sh ]; then
  echo "skip: scripts/test-worktree-tooling.sh no encontrado"
elif [ "${GENTLE_TOOLING_TESTS:-}" = "0" ]; then
  echo "skip: GENTLE_TOOLING_TESTS=0, el arnés no se corre dentro de un fixture"
else
  ./scripts/test-worktree-tooling.sh
fi

echo "== biome =="
if command -v pnpm >/dev/null 2>&1 && [ -f package.json ]; then
  pnpm lint
else
  echo "skip: pnpm/package.json no disponible"
fi

echo "== svelte-check =="
if command -v pnpm >/dev/null 2>&1 && [ -f package.json ]; then
  pnpm check
else
  echo "skip: pnpm/package.json no disponible"
fi

echo "== rust (workspace check) =="
if [ -f Cargo.toml ]; then
  cargo check --workspace
else
  echo "skip: Cargo.toml no encontrado"
fi

echo "== rust (test workspace) =="
if [ -f src-tauri/Cargo.toml ]; then
  cargo test --workspace
else
  echo "skip: src-tauri/Cargo.toml no encontrado"
fi

echo "== vitest =="
if command -v pnpm >/dev/null 2>&1 && [ -f package.json ]; then
  if node -e "process.exit(require('./package.json').scripts?.test ? 0 : 1)" >/dev/null 2>&1; then
    # One run, stderr kept. A retry (`pnpm test -- --run 2>/dev/null || pnpm test`) hid the first
    # run's output, so a suite that failed once and passed once looked green with no trace of the
    # failure. `pnpm test` is already `vitest run`, so no `--run` is needed either.
    pnpm test
  else
    echo "skip: script test no definido en package.json"
  fi
else
  echo "skip: pnpm/package.json no disponible"
fi

echo "== parity =="
# La medición del corpus es parte del gate, no opcional: una regresión de paridad sólo se ve cuando
# alguien mide, y esto es lo único que la mide sola en cada pasada. Va al final porque tarda minutos.
./scripts/parity/run.sh

echo "== baseline (FlatCAM, opcional) =="
# El baseline necesita un intérprete Python con FlatCAM instalado, que no está garantizado en ninguna
# máquina (ni en CI, y menos en Windows). Por eso es opt-in: corre sólo cuando FLATCAM_PYTHON nombra
# un ejecutable, y el skip dice cómo habilitarlo.
if [ -z "${FLATCAM_PYTHON:-}" ]; then
  echo "skip: FLATCAM_PYTHON no está definido; el baseline de FlatCAM no corre (FLATCAM_PYTHON=<python de FlatCAM> ./scripts/check.sh)"
elif [ ! -x "$FLATCAM_PYTHON" ]; then
  echo "skip: FLATCAM_PYTHON=$FLATCAM_PYTHON no es ejecutable; el baseline de FlatCAM no corre"
else
  ./scripts/baseline/run.sh
fi

echo "all gates green"
