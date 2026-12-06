#!/usr/bin/env bash
set -euo pipefail

# Visual review de cam-ui contra fixtures/ui usando sway headless.
# Corre en background (compositor propio), no toca tu sesión Hyprland.
#
# Uso:
#   scripts/ui-review-sway.sh            # todas las escenas egui del manifest
#   scripts/ui-review-sway.sh settings   # una escena egui
#
# El manifest también cataloga las escenas del workbench Svelte (`renderer: "tauri"`); esas no las
# captura este arnés porque no son ventanas egui. `scripts/ui-review-svelte.sh` se encarga de ellas.
# La comparación y su tolerancia viven en `scripts/lib/ui-diff.py`, compartidas con ese arnés.
#
# Requisitos: sway, grim, jq, python3, cargo.

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="$ROOT/fixtures/ui/manifest.json"
DIFF_DIR="$ROOT/target/ui-review-diffs"
SCENES="${*:-}"

for cmd in sway grim jq python3 cargo; do
  command -v "$cmd" >/dev/null || { echo "falta comando: $cmd" >&2; exit 1; }
done

[[ -f "$MANIFEST" ]] || { echo "falta manifest: $MANIFEST" >&2; exit 1; }

mkdir -p "$DIFF_DIR"

if [[ -n "$SCENES" ]]; then
  scene_ids=($SCENES)
  for scene in "${scene_ids[@]}"; do
    renderer=$(jq -r --arg id "$scene" '.scenes[] | select(.id == $id) | .renderer // empty' "$MANIFEST")
    # Tres diagnósticos distintos: un id que no existe no es una escena del otro renderer. Mandar a
    # `ui-review-svelte.sh` con un typo hace que ese arnés rechace el mismo id, y el operador se
    # queda sin saber que el problema es el nombre.
    if [[ -z "$renderer" ]]; then
      echo "ui-review-sway: escena desconocida: $scene" >&2
      echo "escenas egui: $(jq -r '[.scenes[] | select(.renderer == "egui") | .id] | join(", ")' "$MANIFEST")" >&2
      exit 2
    fi
    if [[ "$renderer" != "egui" ]]; then
      echo "ui-review-sway: $scene no es una escena egui (renderer=$renderer); usá scripts/ui-review-svelte.sh" >&2
      exit 2
    fi
  done
else
  mapfile -t scene_ids < <(jq -r '.scenes[] | select(.renderer == "egui") | .id' "$MANIFEST")
fi

# Sway headless en un socket propio para no tocar la sesión actual.
export WLR_BACKENDS=headless
export WLR_RENDERER=pixman
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
SWAY_SOCKET_NAME="campilot-ui-review-$$"
SWAY_LOG="$DIFF_DIR/sway.log"
SWAY_CONF="$DIFF_DIR/sway-review.conf"

cat > "$SWAY_CONF" <<CONF
output HEADLESS-1 resolution 1920x1200
output HEADLESS-1 scale 1
xwayland disable
for_window [title="campilot"] fullscreen enable, border none
exec true
CONF

BEFORE_WL="$(ls "$XDG_RUNTIME_DIR"/wayland-* 2>/dev/null | sort || true)"
sway -c "$SWAY_CONF" >"$SWAY_LOG" 2>&1 &
SWAY_PID=$!
cleanup() {
  if kill -0 "$SWAY_PID" 2>/dev/null; then
    kill "$SWAY_PID" 2>/dev/null || true
    wait "$SWAY_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

# Esperar a que sway exponga el socket IPC y el WAYLAND_DISPLAY propio.
for _ in $(seq 1 100); do
  SWAYSOCK="$(ls "$XDG_RUNTIME_DIR"/sway-ipc.*."$SWAY_PID".sock 2>/dev/null | head -1 || true)"
  WAYLAND_DISPLAY=""
  while IFS= read -r sock; do
    [[ -z "$sock" ]] && continue
    if ! grep -qx "$sock" <<<"$BEFORE_WL"; then
      WAYLAND_DISPLAY="$(basename "$sock")"
      break
    fi
  done < <(ls "$XDG_RUNTIME_DIR"/wayland-* 2>/dev/null | grep -v '\.lock$' | sort || true)
  [[ -n "$SWAYSOCK" && -n "$WAYLAND_DISPLAY" ]] && break
  sleep 0.1
done
if [[ -z "${SWAYSOCK:-}" || -z "${WAYLAND_DISPLAY:-}" ]]; then
  echo "sway no arrancó; ver $SWAY_LOG" >&2
  exit 1
fi
export SWAYSOCK WAYLAND_DISPLAY

echo "sway headless pid=$SWAY_PID sock=$SWAYSOCK display=$WAYLAND_DISPLAY"

status=0
# Cada escena que falla se anota con su causa: el run completo tiene que decir cuáles fallaron y por
# qué, no solo el último renglón que se alcanzó a imprimir.
failed=()
for scene in "${scene_ids[@]}"; do
  ref="$ROOT/fixtures/ui/$scene.png"
  if [[ ! -f "$ref" ]]; then
    echo "ui-review: $scene  SKIP  falta referencia $ref"
    status=1
    failed+=("$scene: falta la referencia")
    continue
  fi

  # Ajustar output del headless al tamaño de la referencia.
  read -r width height < <(python3 - "$ref" <<'PY'
import struct,sys
p=sys.argv[1]
with open(p,'rb') as f: f.read(16); w,h=struct.unpack('>II',f.read(8))
print(w,h)
PY
)
  swaymsg "output HEADLESS-1 resolution ${width}x${height} scale 1" >/dev/null

  echo "ui-review: $scene  capturing ${width}x${height}..."
  actual="$DIFF_DIR/$scene.actual.png"
  diff="$DIFF_DIR/$scene.diff.png"
  rm -f "$actual" "$diff"

  CAM_UI_SCENE="$scene" cargo run -p cam-desktop --manifest-path "$ROOT/Cargo.toml" >"$DIFF_DIR/$scene.app.log" 2>&1 &
  APP_PID=$!

  # Esperar a que la ventana aparezca y se renderice. El flag distingue "arrancó y se capturó" de
  # "nunca apareció": sin él, un fallo de build o de lanzamiento se reportaba como una diferencia
  # visual tras esperar el loop completo, que es el diagnóstico equivocado.
  launched=false
  for _ in $(seq 1 120); do
    if swaymsg -t get_tree | jq -e '.. | .name? // empty | select(.=="campilot")' >/dev/null 2>&1; then
      launched=true
      break
    fi
    sleep 0.25
  done

  if [[ "$launched" != true ]]; then
    echo "ui-review: $scene  FAIL  arranque: la ventana no apareció (ver $DIFF_DIR/$scene.app.log)"
    status=1
    failed+=("$scene: no arrancó")
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
    continue
  fi

  sleep 1.5
  grim "$actual" || true

  kill "$APP_PID" 2>/dev/null || true
  wait "$APP_PID" 2>/dev/null || true

  if [[ ! -f "$actual" ]]; then
    echo "ui-review: $scene  FAIL  no se pudo capturar"
    status=1
    failed+=("$scene: no se pudo capturar")
    continue
  fi

  # `|| rc=$?` y no `rc=$?` en la línea siguiente: bajo `set -e` un python3 que sale distinto de cero
  # aborta el script antes de capturar su código, y una escena fallida se llevaba por delante el
  # informe de todas las demás. Guardado así, el loop sigue y el resumen final dice cuántas fallaron.
  rc=0
  python3 "$ROOT/scripts/lib/ui-diff.py" --style sway --name "$scene" "$ref" "$actual" "$diff" || rc=$?
  if [[ $rc -ne 0 ]]; then
    status=1
    failed+=("$scene: diferencia visual (rc=$rc)")
  fi
done

if [[ ${#failed[@]} -gt 0 ]]; then
  echo "ui-review: ${#failed[@]} escena(s) fallaron — ${failed[*]}" >&2
fi

exit $status
