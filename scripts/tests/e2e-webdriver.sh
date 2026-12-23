#!/usr/bin/env bash
# Tests del arnés WebDriver (scripts/e2e-webdriver.sh).
#
# Corren sin display y sin construir nada: leen el script y la skill, y sólo ejecutan el arnés lo
# justo para probar que un modo desconocido, un flujo inexistente o la falta de XDG_RUNTIME_DIR se
# rechazan antes de arrancar sway o tauri-driver. La integración real (un flujo sobre la ventana) es
# opt-in con `scripts/e2e-webdriver.sh run <flujo.sh>` y no corre acá.
set -uo pipefail
# shellcheck source=scripts/tests/lib/common.sh
. "$(dirname "$0")/lib/common.sh"

HARNESS="$REPO_ROOT/scripts/e2e-webdriver.sh"
SKILL="$REPO_ROOT/.agents/skills/e2e-review/SKILL.md"
JUSTFILE="$REPO_ROOT/justfile"

for path in "$HARNESS" "$SKILL" "$JUSTFILE"; do
  if [ ! -f "$path" ]; then
    fail "missing file: $path"
    summary
    exit 1
  fi
done

# La receta de un target de `just`: líneas después de `target:` (con parámetros opcionales) hasta el
# siguiente target sin indentar.
recipe() { # target
  awk -v target="$1" '
    $0 ~ "^" target "([[:space:]].*)?:[[:space:]]*$" { inside = 1; next }
    inside && /^[^[:space:]#][^:]*:/ { exit }
    inside { print }
  ' "$JUSTFILE"
}

echo "== la ayuda no arranca nada y nombra el modo run =="
if bash "$HARNESS" >"$WORK/out" 2>"$WORK/err"; then
  pass "sin argumentos sale 0"
else
  fail "sin argumentos no sale 0"
  sed 's/^/      /' "$WORK/err" >&2
fi
if grep -Fq "run" "$WORK/out"; then
  pass "la ayuda lista el modo run"
else
  fail "la ayuda no lista el modo run"
  sed 's/^/      /' "$WORK/out" >&2
fi
if grep -Eq "sway|tauri-driver" "$WORK/out" "$WORK/err"; then
  fail "la ayuda menciona sway o tauri-driver (no debería arrancar nada)"
else
  pass "la ayuda no menciona sway ni tauri-driver"
fi

echo "== un modo desconocido se rechaza antes de arrancar nada =="
if bash "$HARNESS" definitely-not-a-mode >"$WORK/out" 2>"$WORK/err"; then
  fail "el arnés aceptó un modo desconocido"
else
  pass "el arnés rechaza un modo desconocido"
fi
if grep -Fq "modo desconocido" "$WORK/err"; then
  pass "el rechazo nombra el modo desconocido"
else
  fail "el rechazo no dice «modo desconocido»"
  sed 's/^/      /' "$WORK/err" >&2
fi
if grep -Eq "sway -c|tauri-driver --port" "$WORK/out" "$WORK/err"; then
  fail "el modo desconocido llegó a arrancar sway o tauri-driver"
  sed 's/^/      /' "$WORK/out" >&2
  sed 's/^/      /' "$WORK/err" >&2
else
  pass "no se arranca sway ni tauri-driver para un modo desconocido"
fi

echo "== un flujo inexistente se rechaza antes de arrancar nada =="
if bash "$HARNESS" run "$WORK/no-existe.sh" >"$WORK/out" 2>"$WORK/err"; then
  fail "el arnés aceptó un flujo inexistente"
else
  pass "el arnés rechaza un flujo inexistente"
fi
if grep -Fq "flujo no encontrado" "$WORK/err"; then
  pass "el rechazo dice «flujo no encontrado»"
else
  fail "el rechazo no dice «flujo no encontrado»"
  sed 's/^/      /' "$WORK/err" >&2
fi
if grep -Eq "sway -c|tauri-driver --port" "$WORK/out" "$WORK/err"; then
  fail "el flujo inexistente llegó a arrancar sway o tauri-driver"
else
  pass "no se arranca sway ni tauri-driver para un flujo inexistente"
fi

echo "== sin XDG_RUNTIME_DIR se niega y lo nombra =="
printf 'true\n' >"$WORK/flow.sh"
if env -u XDG_RUNTIME_DIR bash "$HARNESS" run "$WORK/flow.sh" >"$WORK/out" 2>"$WORK/err"; then
  fail "el arnés corrió sin XDG_RUNTIME_DIR"
else
  pass "el arnés se niega a correr sin XDG_RUNTIME_DIR"
fi
if grep -Fq "XDG_RUNTIME_DIR" "$WORK/err"; then
  pass "la negativa nombra XDG_RUNTIME_DIR"
else
  fail "la negativa no nombra XDG_RUNTIME_DIR"
  sed 's/^/      /' "$WORK/err" >&2
fi

echo "== sockets y pids: lo que ya costó una corrida =="
if grep -Eq '^[[:space:]]*unset[[:space:]].*SWAYSOCK.*WAYLAND_DISPLAY' "$HARNESS"; then
  pass "el arnés desetea SWAYSOCK y WAYLAND_DISPLAY antes de arrancar sway"
else
  fail "el arnés no desetea SWAYSOCK y WAYLAND_DISPLAY antes de arrancar sway"
fi
# Bajo `set -u` un trap EXIT que corre antes de asignar el pid reemplaza el fallo real por un
# unbound-variable, así que cada pid que toca el trap tiene que estar protegido.
for pid in sway_pid driver_pid; do
  if grep -Eq "\\$\\{${pid}:-\\}" "$HARNESS"; then
    pass "el trap protege $pid sin asignar"
  else
    fail "el trap expande $pid sin proteger"
  fi
done

echo "== los helpers documentados existen en el arnés =="
for helper in wd_url wd_find wd_click wd_type wd_actions_tab wd_source wd_screenshot wd_delete; do
  if grep -Eq "^${helper}\\(\\)" "$HARNESS"; then
    pass "helper definido: $helper"
  else
    fail "falta el helper: $helper"
  fi
done

echo "== el WebDriver se elige en tiempo de corrida y es el propio =="
# Un puerto fijo deja que el arnés hable con un WebDriver ajeno ya escuchando ahí.
if grep -Eq '(^|[^0-9])4444([^0-9]|$)' "$HARNESS"; then
  fail "el arnés fija el puerto WebDriver 4444"
else
  pass "el arnés no fija el puerto WebDriver 4444"
fi
for needle in 'PORT=$(pick_free_port)' 'tauri-driver --port "$PORT"' 'WD_BASE_URL="http://127.0.0.1:$PORT"'; do
  if grep -Fq -- "$needle" "$HARNESS"; then
    pass "el arnés usa el puerto elegido: $needle"
  else
    fail "falta el puerto elegido en: $needle"
  fi
done
owns_count=$(grep -Fc 'driver_owns_port' "$HARNESS" || true)
if [ "$owns_count" -ge 2 ]; then
  pass "el poll de readiness exige que el listener sea del tauri-driver propio"
else
  fail "el poll de readiness no verifica el dueño del listener"
fi
poll_line=$(grep -n 'WD_BASE_URL/status' "$HARNESS" | head -1 | cut -d: -f1)
alive_line=$(grep -n 'ya no está vivo' "$HARNESS" | head -1 | cut -d: -f1)
session_line=$(grep -n 'wd_call POST /session' "$HARNESS" | head -1 | cut -d: -f1)
if [ -n "$poll_line" ] && [ -n "$alive_line" ] && [ -n "$session_line" ] \
  && [ "$poll_line" -lt "$alive_line" ] && [ "$alive_line" -lt "$session_line" ]; then
  pass "el arnés se niega a crear sesión si su tauri-driver no está vivo"
else
  fail "falta la negativa a crear sesión con un tauri-driver muerto (poll=$poll_line alive=$alive_line session=$session_line)"
fi

echo "== la receta e2e-webdriver pasa el flujo como modo run =="
# Un flujo no vacío tiene que llegar como `run <flujo>`: el arnés rechaza cualquier otro modo.
e2e_recipe=$(recipe e2e-webdriver)
if grep -Eq 'e2e-webdriver\.sh.*" run " \+ flow' <<<"$e2e_recipe"; then
  pass "la receta pasa run antes del flujo"
else
  fail "la receta no pasa run antes del flujo"
  sed 's/^/      /' <<<"$e2e_recipe" >&2
fi

echo "== la skill ya no dice que WebDriver no existe =="
if grep -Eqi 'WebDriver:?[[:space:]]*(not installed|no está instalado)' "$SKILL"; then
  fail "la skill todavía afirma que WebDriver no está disponible"
else
  pass "la skill no afirma que WebDriver no está disponible"
fi
for needle in WebKitWebDriver tauri-driver "scripts/e2e-webdriver.sh run"; do
  if grep -Fq -- "$needle" "$SKILL"; then
    pass "la skill documenta $needle"
  else
    fail "la skill no menciona $needle"
  fi
done

summary
