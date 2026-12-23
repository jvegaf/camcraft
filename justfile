# Camcraft — task runner (Tauri + Svelte + Panda CSS)
#
# `just` lists recipes. `just check` is the gate.

set shell := ["bash", "-uc"]

default:
  @just --list

# Gate principal
check:
  ./scripts/check.sh

check-docs:
  ./scripts/check-docs.sh

check-gaps-states:
  ./scripts/check-gaps-states.sh

records:
  ./scripts/check-records.sh

# Espeja las fichas de `odd/tasks/` en Engram, en la forma que lee su sidebar
odd-mirror:
  node scripts/odd-mirror.mjs

odd-mirror-dry:
  node scripts/odd-mirror.mjs --dry-run

check-worktree:
  @./scripts/check-worktree.sh

# Frontend
install:
  pnpm install

# Panda
codegen:
  pnpm codegen

dev:
  pnpm dev

# Catálogo del design system (dev-only)
ds:
  bash scripts/ds-dev.sh

tauri-dev:
  pnpm codegen
  pnpm tauri dev

run:
  just tauri-dev

build:
  pnpm build

tauri-build:
  pnpm tauri build

lint:
  pnpm lint

fmt:
  pnpm format

fmt-check:
  pnpm lint

check-ui:
  pnpm check

test:
  pnpm test

# Tauri/Rust
check-rust:
  cargo check --workspace

test-rust:
  cargo test --manifest-path src-tauri/Cargo.toml

test-rust-workspace:
  cargo test --workspace

# Gate de rendimiento de importación de placa (tarea 119 S5): compone las dos capas de cobre en
# release y falla si alguna pasa el techo declarado en `cam-geom/tests/board_compose_time.rs`. El
# primer build de release tarda minutos; la medición, ~30 s. Es el mismo gate del job `perf` de CI.
perf:
  ./scripts/perf-board-compose.sh

# Worktrees / ODD
worktree N:
  #!/usr/bin/env bash
  set -euo pipefail
  N="{{N}}"
  MAIN=$(git worktree list --porcelain | awk '/^worktree /{sub(/^worktree /,""); print; exit}')
  cd "$MAIN"
  TASKFILE=$(ls odd/tasks/"$N"-*.md 2>/dev/null | head -1 || true)
  if [ -z "$TASKFILE" ] && [[ "$N" =~ ^[0-9]+$ ]]; then
    PAD=$(printf '%03d' "$((10#$N))")
    TASKFILE=$(ls odd/tasks/"$PAD"-*.md 2>/dev/null | head -1 || true)
    [ -n "$TASKFILE" ] && N="$PAD"
  fi
  if [ -z "$TASKFILE" ]; then
    echo "ERROR: No task document for $N in odd/tasks/." >&2
    exit 1
  fi
  SLUG=$(basename "$TASKFILE" .md)
  SLUG=${SLUG#"$N"-}
  DIR=".worktrees/$N"
  BRANCH="feat/$N-$SLUG"
  mkdir -p .worktrees
  if [ -d "$DIR" ]; then
    echo "Worktree already exists: $DIR"
  else
    git worktree add "$DIR" -b "$BRANCH"
    echo "Created $DIR on $BRANCH"
  fi
  echo "Next: cd $DIR && just claim $N"

claim N:
  @./scripts/claim-task.sh {{N}}

release N:
  @./scripts/release-task.sh {{N}}

deliver N commit="":
  @./scripts/deliver-task.sh {{N}} {{commit}}

hooks:
  @git config --local core.hooksPath .githooks
  @echo "Hooks installed: core.hooksPath = .githooks"
  @echo "Now live: .githooks/pre-commit and .githooks/pre-push"

hooks-off:
  @git config --local --unset core.hooksPath || true
  @echo "Hooks off: core.hooksPath unset, git runs no repo hooks"

test-tooling:
  ./scripts/test-worktree-tooling.sh

# Visual review del workbench Svelte en la ventana Tauri real (sway headless + grim).
# Sin argumentos lista las escenas `renderer: "tauri"`; con una escena captura a target/ui-review-diffs/.
ui-review scene="":
  scripts/ui-review-svelte.sh {{scene}}

# Determinismo de una escena Svelte: dos capturas frías y el delta entre ellas.
ui-review-determinism scene="":
  scripts/ui-review-svelte.sh determinism {{scene}}

# Flujo e2e manejado por WebDriver sobre la ventana Tauri real (sway headless).
# `quote()` cita el flujo: una ruta con espacios o metacaracteres llega entera al arnés.
e2e-webdriver flow="":
  scripts/e2e-webdriver.sh{{ if flow != "" { " run " + quote(flow) } else { "" } }}
