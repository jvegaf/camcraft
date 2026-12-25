#!/usr/bin/env bash
# Tests del arnés WebDriver (scripts/e2e-webdriver.sh).
#
# Corren sin display y sin construir nada: leen el script y la skill, ejecutan el arnés lo justo
# para probar que un modo desconocido, un flujo inexistente, la falta de XDG_RUNTIME_DIR o un
# binario sin la ruta /workbench se rechazan antes de arrancar sway o tauri-driver, y prueban los
# helpers contra un WebDriver de mentira en loopback (nada fuera de 127.0.0.1). La integración real
# (un flujo sobre la ventana) es opt-in con `scripts/e2e-webdriver.sh run <flujo.sh>` y no corre acá.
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
# La ayuda es documentación, no ejecución: ya se probó que sale 0. Lo que importa afirmar acá es
# que el texto no presente las invocaciones con las que el arnés arrancaría procesos; prohibir las
# palabras sway o tauri-driver confundiría documentación con ejecución y rechazaría cambios
# inofensivos del texto de ayuda.
if grep -Eq "sway -c|tauri-driver --port" "$WORK/out" "$WORK/err"; then
  fail "la ayuda presenta invocaciones de arranque de procesos"
  sed 's/^/      /' "$WORK/out" >&2
  sed 's/^/      /' "$WORK/err" >&2
else
  pass "la ayuda no presenta invocaciones de arranque de procesos"
fi
if grep -Fq "uso:" "$WORK/out"; then
  pass "la ayuda imprime el bloque de uso"
else
  fail "la ayuda no imprime el bloque de uso"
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

echo "== el directorio de datos es aislado y se comparte con el flujo =="
# El arnés corre la app contra $TMP_ROOT/data (nunca contra ~/.local/share/... del usuario) y
# exporta el mismo camino como CAMCRAFT_E2E_DATA_DIR para que el flujo pueda sembrar tools.sqlite.
# Si el llamador fijó CAMCRAFT_DATA_DIR, se respeta tal cual.
for needle in 'CAMCRAFT_DATA_DIR' 'CAMCRAFT_E2E_DATA_DIR' '$TMP_ROOT/data' 'setup_data_dir'; do
  if grep -Fq -- "$needle" "$HARNESS"; then
    pass "el arnés nombra $needle"
  else
    fail "el arnés no nombra $needle"
  fi
done
if grep -Eq '^[[:space:]]*setup_data_dir[[:space:]]*$' "$HARNESS"; then
  pass "main instala el directorio de datos aislado"
else
  fail "main no llama a setup_data_dir"
fi
bash "$HARNESS" >"$WORK/out" 2>"$WORK/err"
if grep -Fq 'CAMCRAFT_DATA_DIR' "$WORK/out"; then
  pass "la ayuda documenta CAMCRAFT_DATA_DIR"
else
  fail "la ayuda no documenta CAMCRAFT_DATA_DIR"
fi
if grep -Fq 'CAMCRAFT_E2E_DATA_DIR' "$WORK/out"; then
  pass "la ayuda documenta CAMCRAFT_E2E_DATA_DIR"
else
  fail "la ayuda no documenta CAMCRAFT_E2E_DATA_DIR"
fi
# Prueba funcional de setup_data_dir sin arrancar sway ni driver: al importar el arnés sólo se
# definen funciones, así que se puede llamar la del directorio de datos con un TMP_ROOT de prueba.
rm -rf "$WORK/data-iso"
mkdir -p "$WORK/data-iso"
if (
  TMP_ROOT="$WORK/data-iso"
  unset CAMCRAFT_DATA_DIR CAMCRAFT_E2E_DATA_DIR
  # shellcheck source=scripts/e2e-webdriver.sh
  source "$HARNESS" >/dev/null 2>&1
  setup_data_dir
  [[ -d "$TMP_ROOT/data" ]] || exit 10
  [[ "$CAMCRAFT_DATA_DIR" == "$WORK/data-iso/data" ]] || exit 11
  [[ "$CAMCRAFT_E2E_DATA_DIR" == "$WORK/data-iso/data" ]] || exit 12
  bash -uc '[[ "$CAMCRAFT_DATA_DIR" == "$CAMCRAFT_E2E_DATA_DIR" ]]'
) >"$WORK/out" 2>"$WORK/err"; then
  pass "sin CAMCRAFT_DATA_DIR, setup_data_dir crea y exporta \$TMP_ROOT/data"
else
  fail "setup_data_dir no aisló el directorio de datos (exit $?)"
  sed 's/^/      /' "$WORK/err" >&2
fi
rm -rf "$WORK/data-override"
mkdir -p "$WORK/data-override"
if (
  TMP_ROOT="$WORK/data-override"
  # shellcheck source=scripts/e2e-webdriver.sh
  source "$HARNESS" >/dev/null 2>&1
  unset CAMCRAFT_E2E_DATA_DIR
  CAMCRAFT_DATA_DIR="$WORK/data-del-llamador"
  setup_data_dir
  [[ -d "$WORK/data-del-llamador" ]] || exit 10
  [[ ! -e "$TMP_ROOT/data" ]] || exit 11
  [[ "$CAMCRAFT_DATA_DIR" == "$WORK/data-del-llamador" ]] || exit 12
  [[ "$CAMCRAFT_E2E_DATA_DIR" == "$WORK/data-del-llamador" ]] || exit 13
) >"$WORK/out" 2>"$WORK/err"; then
  pass "con CAMCRAFT_DATA_DIR del llamador, se respeta y se reenvía al flujo"
else
  fail "setup_data_dir no respetó CAMCRAFT_DATA_DIR del llamador (exit $?)"
  sed 's/^/      /' "$WORK/err" >&2
fi
rm -rf "$WORK/data-del-llamador"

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
# Un flujo no vacío tiene que llegar como `run <flujo>`: el arnés rechaza cualquier otro modo. Se
# afirma semánticamente — el arnés, el modo run y el flujo interpolado — y no una expresión
# literal: qué tan citado va el flujo no cambia el modo de corrida (lo que la cita sí cambia lo
# prueba el dry-run de abajo con una ruta con espacios).
e2e_recipe=$(recipe e2e-webdriver)
if grep -Eq 'e2e-webdriver\.sh' <<<"$e2e_recipe"; then
  pass "la receta invoca el arnés"
else
  fail "la receta no invoca el arnés"
  sed 's/^/      /' <<<"$e2e_recipe" >&2
fi
if grep -Eq '" run "' <<<"$e2e_recipe"; then
  pass "la receta pasa run antes del flujo"
else
  fail "la receta no pasa run antes del flujo"
  sed 's/^/      /' <<<"$e2e_recipe" >&2
fi
if grep -Eq '\+[[:space:]]*quote\( *flow *\)|\+[[:space:]]*flow([[:space:]]|})' <<<"$e2e_recipe"; then
  pass "la receta interpola el flujo"
else
  fail "la receta no interpola el flujo"
  sed 's/^/      /' <<<"$e2e_recipe" >&2
fi

echo "== just cita el flujo: una ruta con espacios y metacaracteres sobrevive al dry-run =="
# R1-001: la interpolación sin citar partía la ruta en palabras y dejaba que el shell expandiera
# metacaracteres. El dry-run muestra la orden sin ejecutarla: la ruta entera tiene que aparecer
# dentro de una cadena citada por el shell.
flow_path="$WORK/con espacio\$([ -f /etc/passwd ]).sh"
if just --dry-run e2e-webdriver "$flow_path" >"$WORK/out" 2>&1; then
  pass "just evalúa la receta en dry-run"
else
  fail "just --dry-run e2e-webdriver no evaluó"
  sed 's/^/      /' "$WORK/out" >&2
fi
if grep -Eq "run '[^']*\.sh'" "$WORK/out"; then
  pass "la ruta con espacios llega citada tras run"
else
  fail "la ruta con espacios no llega citada tras run"
  sed 's/^/      /' "$WORK/out" >&2
fi
if grep -Fq -- '$([ -f /etc/passwd ])' "$WORK/out"; then
  pass "los metacaracteres de la ruta llegan literales, no a interpolar"
else
  fail "los metacaracteres de la ruta no llegan literales"
  sed 's/^/      /' "$WORK/out" >&2
fi

echo "== un binario sin la ruta /workbench se rechaza antes de arrancar nada =="
# R3-APP-GUARD-WEAK: un binario fresco que no abriera el workbench pasaba la guardia de
# ejecutabilidad y frescura. Ahora el arnés exige la ruta embebida; la prueba corre con shims para
# que la negativa salga por la ruta faltante y no por una carencia del entorno, y sin que nada
# arranque de verdad.
mkdir -p "$WORK/bin"
for shim in sway swaymsg jq curl base64 tauri-driver WebKitWebDriver; do
  printf '#!/usr/bin/env bash\necho shim-%s-corrió >>"$SHIM_LOG"\nexit 1\n' "$shim" >"$WORK/bin/$shim"
  chmod +x "$WORK/bin/$shim"
done
printf 'binario de mentira\n' >"$WORK/fake-app"
chmod +x "$WORK/fake-app"
rm -f "$WORK/shim.log"
if PATH="$WORK/bin:$PATH" SHIM_LOG="$WORK/shim.log" NATIVE_DRIVER="$WORK/bin/WebKitWebDriver" \
  XDG_RUNTIME_DIR="$WORK/xdg-run" CAMCRAFT_E2E_APP="$WORK/fake-app" \
  bash "$HARNESS" run "$WORK/flow.sh" >"$WORK/out" 2>"$WORK/err"; then
  fail "el arnés aceptó un binario sin la ruta /workbench"
else
  pass "el arnés rechaza un binario sin la ruta /workbench"
fi
if grep -Fq "/workbench" "$WORK/err"; then
  pass "la negativa nombra la ruta /workbench y cómo reconstruir"
else
  fail "la negativa no nombra la ruta /workbench"
  sed 's/^/      /' "$WORK/err" >&2
fi
if [ -e "$WORK/shim.log" ]; then
  fail "un shim del entorno llegó a correr en la negativa"
  sed 's/^/      /' "$WORK/shim.log" >&2
else
  pass "ningún shim corrió: la negativa sale antes del compositor"
fi

echo "== en fallo, las colas de los logs llegan a stderr antes de borrar el directorio =="
# R4-002: los mensajes de fallo mandan a leer sway.log y tauri-driver.log, pero el trap EXIT
# borraba el directorio con ellos adentro. La limpieza se prueba directa: en fallo vuelca las
# colas y borra; en éxito borra sin volcar.
rm -rf "$WORK/tmp-logs"
mkdir -p "$WORK/tmp-logs"
printf 'sway: no se pudo crear la salida\n' >"$WORK/tmp-logs/sway.log"
printf 'tauri-driver: escuchando\n' >"$WORK/tmp-logs/tauri-driver.log"
if (
  WD_SESSION_ACTIVE=0
  TMP_ROOT="$WORK/tmp-logs"
  # shellcheck source=scripts/e2e-webdriver.sh
  source "$HARNESS" >/dev/null 2>&1
  trap 'cleanup' EXIT
  exit 3
) 2>"$WORK/err"; then
  fail "un subshell con exit 3 salió 0"
else
  pass "el fallo propaga su código de salida"
fi
if grep -Fq "sway: no se pudo crear la salida" "$WORK/err"; then
  pass "en fallo, la cola de sway.log llega a stderr"
else
  fail "en fallo, la cola de sway.log no llegó a stderr"
  sed 's/^/      /' "$WORK/err" >&2
fi
if [ -e "$WORK/tmp-logs" ]; then
  fail "la limpieza dejó el directorio de logs sin borrar"
else
  pass "en fallo, el directorio de logs se borra igual"
fi
rm -rf "$WORK/tmp-logs-ok"
mkdir -p "$WORK/tmp-logs-ok"
printf 'sway: salida creada\n' >"$WORK/tmp-logs-ok/sway.log"
(
  WD_SESSION_ACTIVE=0
  TMP_ROOT="$WORK/tmp-logs-ok"
  # shellcheck source=scripts/e2e-webdriver.sh
  source "$HARNESS" >/dev/null 2>&1
  trap 'cleanup' EXIT
) >"$WORK/out" 2>"$WORK/err"
if [ -e "$WORK/tmp-logs-ok" ]; then
  fail "la limpieza en éxito dejó el directorio de logs"
else
  pass "en éxito, el directorio de logs se borra"
fi
if grep -Fq "sway: salida creada" "$WORK/err"; then
  fail "la limpieza en éxito volcó logs que nadie pidió"
else
  pass "en éxito, no se vuelcan logs"
fi

echo "== el arnés pone techo de tiempo a curl y nombra la tecla Tab =="
if grep -Eq -- '--max-time' "$HARNESS"; then
  pass "las llamadas curl del arnés tienen --max-time"
else
  fail "hay llamadas curl del arnés sin --max-time"
fi
# El techo global sigue en 180 s para que un driver o una app colgados fallen rápido en cualquier
# llamada (screenshots y pasos ordinarios incluidos); el llamador puede ajustarlo.
if (
  unset WD_CURL_MAX_TIME WD_CALL_MAX_TIME
  # shellcheck source=scripts/e2e-webdriver.sh
  source "$HARNESS" >/dev/null 2>&1
  [[ "$WD_CURL_MAX_TIME" == 180 ]]
) >"$WORK/out" 2>"$WORK/err"; then
  pass "WD_CURL_MAX_TIME por defecto es 180 s"
else
  fail "WD_CURL_MAX_TIME por defecto no es 180 s"
  sed 's/^/      /' "$WORK/err" >&2
fi
if (
  WD_CURL_MAX_TIME=120
  # shellcheck source=scripts/e2e-webdriver.sh
  source "$HARNESS" >/dev/null 2>&1
  [[ "$WD_CURL_MAX_TIME" == 120 ]]
) >"$WORK/out" 2>"$WORK/err"; then
  pass "el llamador puede fijar WD_CURL_MAX_TIME"
else
  fail "el arnés no respeta WD_CURL_MAX_TIME del llamador"
  sed 's/^/      /' "$WORK/err" >&2
fi
bash "$HARNESS" >"$WORK/out" 2>"$WORK/err"
if grep -Fq 'WD_CURL_MAX_TIME                techo por llamada WebDriver (180 s por defecto)' "$WORK/out"; then
  pass "la ayuda documenta el techo de 180 s por defecto"
else
  fail "la ayuda no documenta el techo de 180 s por defecto"
  sed 's/^/      /' "$WORK/out" >&2
fi
if grep -Fq 'WD_CALL_MAX_TIME' "$WORK/out"; then
  pass "la ayuda documenta WD_CALL_MAX_TIME para elevar una sola llamada"
else
  fail "la ayuda no documenta WD_CALL_MAX_TIME"
  sed 's/^/      /' "$WORK/out" >&2
fi
# Comprobación funcional del override por llamada: un curl de mentira registra --max-time sin
# hablar con ningún driver. WD_CALL_MAX_TIME eleva sólo esa llamada; la creación de sesión conserva
# su propio techo (WD_SESSION_MAX_TIME) aunque el flujo haya fijado el override.
mkdir -p "$WORK/max-time-bin"
printf '#!/usr/bin/env bash\nprintf "%%s\\n" "$*" >>"$CURL_ARGS_LOG"\nprintf "{\\"value\\":null}\\n200\\n"\n' >"$WORK/max-time-bin/curl"
chmod +x "$WORK/max-time-bin/curl"
: >"$WORK/curl-args.log"
if (
  export PATH="$WORK/max-time-bin:$PATH" CURL_ARGS_LOG="$WORK/curl-args.log"
  unset WD_CURL_MAX_TIME WD_CALL_MAX_TIME
  # shellcheck source=scripts/e2e-webdriver.sh
  source "$HARNESS" >/dev/null 2>&1
  WD_BASE_URL="http://127.0.0.1:1"
  wd_call GET "/session/S/url" >/dev/null
  WD_CALL_MAX_TIME=600 wd_call GET "/session/S/url" >/dev/null
  WD_CALL_MAX_TIME=600 wd_call POST /session '{}' >/dev/null
) >"$WORK/out" 2>"$WORK/err"; then
  pass "wd_call aplica el override por llamada sin tocar el default ni el techo de sesión"
else
  fail "wd_call no aplica WD_CALL_MAX_TIME por llamada (exit $?)"
  sed 's/^/      /' "$WORK/err" >&2
fi
max_times=$(grep -o -- '--max-time [0-9]*' "$WORK/curl-args.log" | tr '\n' ' ' || true)
if [[ "$max_times" == '--max-time 180 --max-time 600 --max-time 180 ' ]]; then
  pass "los techos son 180 (default), 600 (override) y 180 (POST /session)"
else
  fail "los techos de curl fueron: ${max_times:-ninguno}"
  sed 's/^/      /' "$WORK/curl-args.log" >&2
fi

echo "== el flujo eleva el techo sólo en el click de Generate plan =="
FLOW="$REPO_ROOT/scripts/e2e-flows/board-flow.sh"
if grep -Fq "WD_CALL_MAX_TIME=600 click_css 'button[aria-label=\"Generate plan\"]'" "$FLOW"; then
  pass "board-flow fija WD_CALL_MAX_TIME=600 en el click de Generate plan"
else
  fail "board-flow no fija WD_CALL_MAX_TIME=600 en el click de Generate plan"
fi
overrides=$(grep -Ec '^[[:space:]]*WD_CALL_MAX_TIME=' "$FLOW" || true)
if [[ "$overrides" == 1 ]]; then
  pass "board-flow no fija el override en ninguna otra llamada"
else
  fail "board-flow fija WD_CALL_MAX_TIME $overrides veces (se esperaba 1)"
fi
if grep -Eq '^WD_KEY_TAB=' "$HARNESS" && grep -Fq '$WD_KEY_TAB' "$HARNESS"; then
  pass "wd_actions_tab usa la constante nombrada WD_KEY_TAB"
else
  fail "wd_actions_tab no usa la constante nombrada WD_KEY_TAB"
fi

echo "== helpers contra un WebDriver de mentira (loopback, sin sway ni driver) =="
# R3-UNPROVED-HARNESS: el cuerpo de corrida vive en `main`, así que importar el arnés define los
# helpers sin arrancar nada. Contra un WebDriver de mentira en 127.0.0.1 se prueba que wd_call
# falla en HTTP 500, en un cuerpo no-JSON, en `.value.error` y con curl cortado, que los helpers
# que descartan salida no se lo tragan, y que el camino feliz de cada helper funciona. La parte
# con compositor sigue opt-in: un flujo real sobre la ventana no corre acá.
if ! command -v python3 >/dev/null; then
  fail "python3 no está disponible para el WebDriver de mentira"
  summary
  exit 1
fi
cat >"$WORK/wd_stub.py" <<'PY'
# WebDriver de mentira: sirve las respuestas de stub-routes.json (la primera regla cuyo método y
# ruta coincidan) y deja constancia de cada pedido en stub-requests.log. Sólo 127.0.0.1.
import http.server
import json
import sys

work = sys.argv[1]

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _handle(self):
        length = int(self.headers.get("Content-Length", 0) or 0)
        body = self.rfile.read(length) if length else b""
        with open(f"{work}/stub-requests.log", "a") as log:
            log.write(f"{self.command} {self.path} {body.decode('utf-8', 'replace')}\n")
        with open(f"{work}/stub-routes.json") as fh:
            routes = json.load(fh)
        route = next((r for r in routes
                      if r["method"] == self.command and self.path == r["path"]), None)
        if route is None:
            status, payload = 404, b'{"value":{"error":"stub: ruta desconocida"}}'
        else:
            status, payload = route["status"], route["body"].encode()
        self.send_response(status)
        if status == 204:
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    do_GET = _handle
    do_POST = _handle
    do_DELETE = _handle

server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
with open(f"{work}/stub.port", "w") as fh:
    fh.write(str(server.server_address[1]))
server.serve_forever()
PY
cat >"$WORK/stub-routes.json" <<'JSON'
[
  {"method": "POST", "path": "/session/S/element/el-1/click", "status": 200, "body": "{\"value\":null}"},
  {"method": "POST", "path": "/session/S/element/el-1/value", "status": 200, "body": "{\"value\":null}"},
  {"method": "POST", "path": "/session/S/actions", "status": 200, "body": "{\"value\":null}"},
  {"method": "POST", "path": "/session/S/element", "status": 200, "body": "{\"value\":{\"element-6066-11e4-a52e-4f735466cecf\":\"el-1\"}}"},
  {"method": "GET", "path": "/session/S/url", "status": 200, "body": "{\"value\":\"http://localhost:1420/\"}"},
  {"method": "GET", "path": "/session/S/source", "status": 200, "body": "{\"value\":\"<html>workbench</html>\"}"},
  {"method": "GET", "path": "/session/S/screenshot", "status": 200, "body": "{\"value\":\"aGVsbG8=\"}"},
  {"method": "DELETE", "path": "/session/S", "status": 204, "body": ""}
]
JSON
python3 "$WORK/wd_stub.py" "$WORK" >/dev/null 2>&1 &
stub_pid=$!
stub_port=""
for _ in $(seq 1 50); do
  [[ -s "$WORK/stub.port" ]] && break
  sleep 0.1
done
if [[ -s "$WORK/stub.port" ]]; then
  stub_port=$(cat "$WORK/stub.port")
  pass "el WebDriver de mentira escucha en 127.0.0.1:$stub_port"
else
  fail "el WebDriver de mentira no arrancó"
  summary
  exit 1
fi

# Corre lo que reciba en un subshell con el arnés importado: define los helpers sin llegar a
# `main`, apunta WD_BASE_URL al stub (después de importar, porque el arnés la reinciia) y se para
# con `set -e` como en un flujo real.
wd_env() {
  (
    set -euo pipefail
    # shellcheck source=scripts/e2e-webdriver.sh
    source "$HARNESS"
    # El arnés reinicia su estado al importar: la sesión y la base se apuntan al stub después.
    WD_BASE_URL="${WD_BASE_URL_OVERRIDE:-http://127.0.0.1:$stub_port}"
    WD_SESSION_ID="S"
    WD_SESSION_ACTIVE=1
    "$@"
  )
}

expect_wd_ok() { # etiqueta — helper… — el helper tiene que salir 0
  local label=$1
  shift
  if wd_env "$@" >"$WORK/out" 2>"$WORK/err"; then
    pass "$label"
  else
    fail "$label (se esperaba exit 0)"
    sed 's/^/      /' "$WORK/err" >&2
  fi
}

expect_wd_fail() { # etiqueta — patrón-stderr — helper… — el helper tiene que fallar nombrando la causa
  local label=$1 pattern=$2
  shift 2
  if wd_env "$@" >"$WORK/out" 2>"$WORK/err"; then
    fail "$label (se esperaba un fallo, salió 0)"
  elif grep -Eq -- "$pattern" "$WORK/err"; then
    pass "$label"
  else
    fail "$label (el fallo no dice nada de «$pattern»)"
    sed 's/^/      /' "$WORK/err" >&2
  fi
}

if [[ "$(wd_env wd_url)" == "http://localhost:1420/" ]]; then
  pass "wd_url imprime la URL que ve la app"
else
  fail "wd_url no imprime la URL del stub"
fi
if [[ "$(wd_env wd_find css '#toolpaths')" == "el-1" ]]; then
  pass "wd_find devuelve el id del elemento"
else
  fail "wd_find no devuelve el id del stub"
fi
expect_wd_ok "wd_click sale 0 en el camino feliz" wd_click el-1
expect_wd_ok "wd_type sale 0 en el camino feliz" wd_type el-1 hola
expect_wd_ok "wd_actions_tab sale 0 en el camino feliz" wd_actions_tab
expect_wd_ok "wd_source sale 0 en el camino feliz" wd_source "$WORK/dom.html"
expect_wd_ok "wd_screenshot sale 0 en el camino feliz" wd_screenshot "$WORK/shot.png"
expect_wd_ok "wd_delete tolera el 204 sin cuerpo" wd_delete
if grep -Fq '<html>workbench</html>' "$WORK/dom.html"; then
  pass "wd_source guarda el DOM"
else
  fail "wd_source no guardó el DOM del stub"
fi
if grep -Fq 'hello' "$WORK/shot.png"; then
  pass "wd_screenshot guarda el PNG decodificado"
else
  fail "wd_screenshot no decodificó el PNG del stub"
fi
if grep -Fq 'POST /session/S/element/el-1/value {"text":"hola"' "$WORK/stub-requests.log"; then
  pass "wd_type manda el texto al endpoint de value"
else
  fail "wd_type no mandó el texto al endpoint de value"
  sed 's/^/      /' "$WORK/stub-requests.log" >&2
fi
if grep -Eq 'POST /session/S/actions .*e004' "$WORK/stub-requests.log"; then
  pass "wd_actions_tab manda Tab (\\ue004) al endpoint de actions"
else
  fail "wd_actions_tab no mandó Tab al endpoint de actions"
  sed 's/^/      /' "$WORK/stub-requests.log" >&2
fi
if grep -Fq 'DELETE /session/S' "$WORK/stub-requests.log"; then
  pass "wd_delete borra la sesión"
else
  fail "wd_delete no pidió el DELETE de sesión"
fi

# R3-002: los helpers se exportan con `export -f` para correr en un Bash hijo, así que las
# constantes que leen tienen que llegar exportadas también. Con `bash -uc` (nounset) una constante
# no exportada rompe el helper antes de llegar al WebDriver; sin nounset, el Tab saldría vacío.
: >"$WORK/stub-requests.log"
if wd_env bash -uc '[[ -n $WD_CURL_MAX_TIME && -n $WD_SESSION_MAX_TIME && -n $WD_KEY_TAB ]] && wd_actions_tab' \
  >"$WORK/out" 2>"$WORK/err"; then
  pass "wd_actions_tab corre en un Bash hijo bajo set -u"
else
  fail "wd_actions_tab falla en un Bash hijo bajo set -u: constantes sin exportar"
  sed 's/^/      /' "$WORK/err" >&2
fi
if grep -Eq 'POST /session/S/actions .*e004' "$WORK/stub-requests.log"; then
  pass "el Bash hijo manda Tab con WD_KEY_TAB exportada"
else
  fail "el Bash hijo no manda Tab: WD_KEY_TAB no llegó exportada"
  sed 's/^/      /' "$WORK/stub-requests.log" >&2
fi

# Fallo por status HTTP: un 500 con cuerpo no-WebDriver no puede pasar por éxito, y `wd_click`,
# que descarta la salida, tiene que fallar igual.
jq '.[0].status = 500 | .[0].body = "boom: error del gateway"' "$WORK/stub-routes.json" >"$WORK/routes.new"
mv "$WORK/routes.new" "$WORK/stub-routes.json"
expect_wd_fail "wd_click falla en HTTP 500 aunque descarte la salida" 'HTTP 500' wd_click el-1

# Fallo por cuerpo no-JSON con status 200: el error de un gateway arriba del WebDriver llega en HTML.
jq '.[1].body = "<html>Gateway dice: no</html>"' "$WORK/stub-routes.json" >"$WORK/routes.new"
mv "$WORK/routes.new" "$WORK/stub-routes.json"
expect_wd_fail "wd_type falla ante un cuerpo no-JSON con status 200" 'no es JSON' wd_type el-1 hola

# Fallo por error de WebDriver en el cuerpo: `.value.error` se nombra, no se esconde.
jq '.[3].body = "{\"value\":{\"error\":\"no such window\"}}"' "$WORK/stub-routes.json" >"$WORK/routes.new"
mv "$WORK/routes.new" "$WORK/stub-routes.json"
expect_wd_fail "wd_find propaga el .value.error del WebDriver" 'no such window' wd_find css '#toolpaths'

# Fallo por curl mismo: sin listener, el error es de conexión y se nombra.
WD_BASE_URL_OVERRIDE="http://127.0.0.1:1" expect_wd_fail "wd_url falla con curl cortado" 'falló curl' wd_url

kill "$stub_pid" 2>/dev/null || true
wait "$stub_pid" 2>/dev/null || true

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
