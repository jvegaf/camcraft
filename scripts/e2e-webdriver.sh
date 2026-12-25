#!/usr/bin/env bash
# Maneja la ventana Tauri real con WebDriver (tauri-driver + WebKitWebDriver) sobre sway headless.
#
#   scripts/e2e-webdriver.sh                       # ayuda; no arranca nada
#   scripts/e2e-webdriver.sh run <flujo.sh> [args]  # un flujo e2e sobre una sesión WebDriver
#
# El flujo corre con `set -euo pipefail`, recibe sus args en `$@` y tiene disponibles los helpers
# `wd_url`, `wd_find`, `wd_click`, `wd_type`, `wd_actions_tab`, `wd_source`, `wd_screenshot` y
# `wd_delete` (ver `usage`). La limpieza (borrar sesión, matar driver y sway) siempre corre en un
# trap EXIT con cada pid protegido.
#
# Entorno verificado en esta máquina: `tauri-driver --port <libre> --native-driver /usr/bin/WebKitWebDriver`
# responde `GET /status` con `{"value":{"ready":true,...}}`; `WebKitWebDriver` viene del paquete
# webkitgtk-6.0 (binario /bin/WebKitWebDriver) y sí habla con el runtime webkit2gtk-4.1 de Tauri.
# Los endpoints de elemento exigen `Content-Type: application/json` incluso con cuerpo vacío.
#
# El binario de la app (`CAMCRAFT_E2E_APP`, por defecto target/debug/camcraft) NO se construye aquí:
# este arnés no tiene una segunda ruta de build. El binario lo produce `just ui-review svelte-workbench`,
# que embebe la ruta /workbench en el bundle de assets; un `cargo build` normal cargaría devUrl
# (http://localhost:1420) y la ventana no abriría el workbench. Si falta o es más viejo que `src/`,
# el script se niega y nombra ese comando.
#
# Semillas de sólo-debug: `CAMCRAFT_E2E_BOARD` y `CAMCRAFT_E2E_SCRIPT` se reenvían al proceso de la
# app tal como vengan del entorno del llamador; sin ellas la ventana arranca vacía. El diálogo nativo
# de archivos de GTK sigue fuera del alcance de WebDriver, así que la forma de abrir archivos es esa.
#
# La app NO toca los datos reales del usuario: por defecto corre con `CAMCRAFT_DATA_DIR` apuntando a
# `$TMP_ROOT/data` y ese mismo camino se exporta como `CAMCRAFT_E2E_DATA_DIR` para que el flujo
# pueda sembrar `tools.sqlite` con la biblioteca de la corrida. Si el llamador fijó
# `CAMCRAFT_DATA_DIR`, se respeta y también se reenvía como `CAMCRAFT_E2E_DATA_DIR`.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
W=${W:-1440}
H=${H:-900}
PORT=""
NATIVE_DRIVER=${NATIVE_DRIVER:-/usr/bin/WebKitWebDriver}
APP=${CAMCRAFT_E2E_APP:-$ROOT/target/debug/camcraft}

# Techo de tiempo de cada llamada WebDriver en segundos: sin él, un driver colgado dejaba al flujo
# esperando para siempre. Es por llamada (screenshot incluida), no por corrida: 180 s basta para
# fallar rápido ante un driver o una app colgados (el llamador puede ajustarlo con WD_CURL_MAX_TIME).
# Un flujo puede elevar el techo para una sola llamada con WD_CALL_MAX_TIME=<seg> delante del helper;
# con el join de NCC (`540304d`), el click de `Generate plan` sobre el binario debug supera 180 s.
WD_CURL_MAX_TIME=${WD_CURL_MAX_TIME:-180}
# La creación de sesión lanza la app, que siembra CAMCRAFT_E2E_BOARD al abrir: eso tarda más que
# una llamada de flujo (medido: el siembado del tablero kicad-2l-simple pasa de los 30 s), así que
# lleva su propio techo.
WD_SESSION_MAX_TIME=180

# Tab en la codificación de teclas de WebDriver (\uE004 en la spec, §keyboard-actions): el cuerpo
# del JSON lo lleva como escape literal y el driver lo decodifica.
WD_KEY_TAB='\ue004'

WD_BASE_URL=""
WD_SESSION_ID=""
WD_SESSION_ACTIVE=0

usage() {
  cat <<'TXT'
uso:
  scripts/e2e-webdriver.sh                        muestra esta ayuda (no arranca nada)
  scripts/e2e-webdriver.sh run <flujo.sh> [args]   corre un flujo e2e sobre una sesión WebDriver

el flujo corre con `set -euo pipefail`, recibe sus args en `$@` y puede usar:
  wd_url                          imprime la URL que ve la app
  wd_find <css|xpath> <valor>      imprime el id del elemento
  wd_click <id>                   hace click en el elemento
  wd_type <id> <texto>             escribe texto en el elemento
  wd_actions_tab                  manda una tecla Tab por POST /actions
  wd_source <ruta>                guarda el DOM en <ruta>
  wd_screenshot <ruta>            guarda un PNG en <ruta>
  wd_delete                       borra la sesión WebDriver

variables:
  CAMCRAFT_E2E_APP                binario de la app (por defecto target/debug/camcraft)
  CAMCRAFT_E2E_BOARD              tablero sembrado al abrir (sólo debug)
  CAMCRAFT_E2E_SCRIPT             script sembrado al abrir (sólo debug)
  CAMCRAFT_DATA_DIR               datos de la app (por defecto $TMP_ROOT/data; si lo fija el llamador, se respeta)
  CAMCRAFT_E2E_DATA_DIR           el mismo directorio, exportado al flujo para sembrar tools.sqlite
  WD_CURL_MAX_TIME                techo por llamada WebDriver (180 s por defecto)
  WD_CALL_MAX_TIME                override del techo para una sola llamada (ej. WD_CALL_MAX_TIME=600 wd_click <id>)
  W, H                            tamaño de la salida headless (1440x900)
TXT
}

# --- llamadas WebDriver ---------------------------------------------------
# `wd_call <método> <ruta> [json]` imprime la respuesta cruda y falla en cuanto algo salió mal, para
# que un helper que descarta su salida no siga el flujo como si hubiera funcionado:
#   - curl mismo cortó (sin respuesta, con techo WD_CALL_MAX_TIME o WD_CURL_MAX_TIME),
#   - el status HTTP no es 2xx (un gateway contesta su error sin WebDriver de por medio),
#   - el cuerpo no es JSON (el error del gateway arriba llega en HTML),
#   - o `.value.error` viene en la respuesta.
# Sin el chequeo de status y de cuerpo, un HTTP 500 no-WebDriver pasaba por éxito y `wd_click`
# seguía el flujo como si el click hubiera caído.
wd_call() {
  local method=$1 path=$2 body=${3:-} resp http_code max_time=${WD_CALL_MAX_TIME:-$WD_CURL_MAX_TIME}
  # Crear sesión lanza la app: lleva su propio techo (WD_SESSION_MAX_TIME).
  [[ "$method $path" == "POST /session" ]] && max_time=$WD_SESSION_MAX_TIME
  local args=(-sS -X "$method" -H 'Content-Type: application/json' --max-time "$max_time")
  [[ -n "$body" ]] && args+=(--data "$body")
  # `-w` agrega `\n<status>` tras el cuerpo: separar el status sin un pedido extra. Los cuerpos
  # multi-línea quedan intactos porque el corte es desde la última nueva línea.
  if ! resp=$(curl "${args[@]}" -w $'\n%{http_code}' "$WD_BASE_URL$path" 2>&1); then
    echo "wd: falló curl $method $path: $resp" >&2
    return 1
  fi
  http_code=${resp##*$'\n'}
  resp=${resp%$'\n'*}
  if [[ ! "$http_code" =~ ^2[0-9]{2}$ ]]; then
    echo "wd: HTTP $http_code en $method $path: $resp" >&2
    return 1
  fi
  # Un cuerpo vacío es válido (DELETE de sesión contesta 204 sin cuerpo); lo que no es JSON no lo es.
  if [[ -n "$resp" ]] && ! jq -e . >/dev/null 2>&1 <<<"$resp"; then
    echo "wd: la respuesta de $method $path (HTTP $http_code) no es JSON: $resp" >&2
    return 1
  fi
  if jq -e '.value.error' >/dev/null 2>&1 <<<"$resp"; then
    jq -r '.value.message // .value.error' <<<"$resp" >&2
    return 1
  fi
  printf '%s' "$resp"
}

wd_url() {
  wd_call GET "/session/$WD_SESSION_ID/url" | jq -r '.value'
}

wd_find() { # css|xpath valor
  local using=$1 value=$2 strategy payload resp id
  case "$using" in
    css) strategy="css selector" ;;
    xpath) strategy="xpath" ;;
    *) echo "wd_find: selector desconocido: $using (css|xpath)" >&2; return 2 ;;
  esac
  payload=$(jq -cn --arg u "$strategy" --arg v "$value" '{using: $u, value: $v}')
  resp=$(wd_call POST "/session/$WD_SESSION_ID/element" "$payload") || return 1
  id=$(jq -r '.value["element-6066-11e4-a52e-4f735466cecf"] // empty' <<<"$resp")
  [[ -n "$id" ]] || { echo "wd_find: la respuesta no trae id de elemento" >&2; return 1; }
  printf '%s\n' "$id"
}

wd_click() { # id
  wd_call POST "/session/$WD_SESSION_ID/element/$1/click" '{}' >/dev/null
}

wd_type() { # id texto
  local payload
  payload=$(jq -cn --arg t "$2" '{text: $t, value: ($t | explode)}')
  wd_call POST "/session/$WD_SESSION_ID/element/$1/value" "$payload" >/dev/null
}

wd_actions_tab() {
  wd_call POST "/session/$WD_SESSION_ID/actions" \
    "{\"actions\":[{\"type\":\"key\",\"id\":\"keyboard\",\"actions\":[{\"type\":\"keyDown\",\"value\":\"$WD_KEY_TAB\"},{\"type\":\"keyUp\",\"value\":\"$WD_KEY_TAB\"}]}]}" >/dev/null
}

wd_source() { # ruta
  wd_call GET "/session/$WD_SESSION_ID/source" | jq -r '.value' >"$1"
}

wd_screenshot() { # ruta
  wd_call GET "/session/$WD_SESSION_ID/screenshot" | jq -r '.value' | base64 -d >"$1"
}

wd_delete() {
  [[ "$WD_SESSION_ACTIVE" == 1 ]] || return 0
  wd_call DELETE "/session/$WD_SESSION_ID" >/dev/null || true
  WD_SESSION_ACTIVE=0
}

# Un flujo puede lanzar `bash` y esperar los helpers adentro: se exportan junto con las variables
# que leen (las constantes de tiempo y la tecla Tab incluidas: un hijo con `set -u` fallaba con
# «unbound variable» antes de llegar al WebDriver). La sesión vive en este proceso; `wd_delete` en
# un subproceso no cambia el estado de acá.
export WD_BASE_URL WD_SESSION_ID WD_SESSION_ACTIVE WD_CURL_MAX_TIME WD_CALL_MAX_TIME WD_SESSION_MAX_TIME WD_KEY_TAB
export -f wd_call wd_url wd_find wd_click wd_type wd_actions_tab wd_source wd_screenshot wd_delete

# El directorio de datos de la corrida se define al nivel del archivo para que los tests puedan
# ejercitarlo al importar el arnés, sin arrancar compositor ni driver.
setup_data_dir() {
  if [[ -n "${CAMCRAFT_DATA_DIR:-}" ]]; then
    CAMCRAFT_E2E_DATA_DIR=$CAMCRAFT_DATA_DIR
  else
    CAMCRAFT_E2E_DATA_DIR=$TMP_ROOT/data
  fi
  mkdir -p "$CAMCRAFT_E2E_DATA_DIR"
  CAMCRAFT_E2E_DATA_DIR=$(cd "$CAMCRAFT_E2E_DATA_DIR" && pwd)
  export CAMCRAFT_DATA_DIR="$CAMCRAFT_E2E_DATA_DIR" CAMCRAFT_E2E_DATA_DIR
}

# La limpieza se define al nivel del archivo (no dentro de `main`) para que también exista al
# importar el arnés: los tests la prueban con un TMP_ROOT suyo.
cleanup() {
  local rc=$?
  trap - EXIT
  if [[ -n "${WD_SESSION_ID:-}" && "${WD_SESSION_ACTIVE:-0}" == 1 ]]; then
    curl -sS --max-time "$WD_CURL_MAX_TIME" -X DELETE -H 'Content-Type: application/json' \
      "$WD_BASE_URL/session/$WD_SESSION_ID" >/dev/null 2>&1 || true
  fi
  [[ -n "${driver_pid:-}" ]] && { kill "$driver_pid" 2>/dev/null || true; wait "$driver_pid" 2>/dev/null || true; }
  [[ -n "${sway_pid:-}" ]] && { kill "$sway_pid" 2>/dev/null || true; wait "$sway_pid" 2>/dev/null || true; }
  # Los mensajes de fallo mandan a leer sway.log y tauri-driver.log: si la corrida falla, volcar su
  # cola a stderr antes de borrar el directorio, o el diagnóstico de causa raíz desaparece con él.
  if [[ "$rc" -ne 0 ]]; then
    local log
    for log in "$TMP_ROOT/sway.log" "$TMP_ROOT/tauri-driver.log"; do
      [[ -s "$log" ]] || continue
      echo "--- últimas líneas de $log ---" >&2
      tail -n 15 "$log" >&2
    done
  fi
  rm -rf "${TMP_ROOT:-}"
  return "$rc"
}

# --- corrida -------------------------------------------------------------
# Todo el cuerpo de corrida vive en `main`: al importar el arnés (source) quedan definidos los
# helpers y las variables exportadas sin arrancar compositor ni driver, que es como los prueban
# los tests contra un WebDriver de mentira. Sólo la ejecución directa llega acá.
main() {
set -euo pipefail
# --- validación temprana: nada de compositor ni driver antes de esto ------
mode=${1:-}
case "$mode" in
  ""|-h|--help)
    usage
    exit 0
    ;;
  run)
    FLOW=${2:-}
    if [[ -z "$FLOW" ]]; then
      usage >&2
      echo "run necesita un archivo de flujo" >&2
      exit 2
    fi
    if [[ ! -f "$FLOW" ]]; then
      echo "flujo no encontrado: $FLOW" >&2
      exit 2
    fi
    shift 2
    FLOW_ARGS=("$@")
    ;;
  *)
    echo "modo desconocido: $mode" >&2
    usage >&2
    exit 2
    ;;
esac

[[ -n "${XDG_RUNTIME_DIR:-}" ]] || { echo "falta XDG_RUNTIME_DIR" >&2; exit 1; }

for cmd in sway swaymsg jq curl base64 tauri-driver; do
  command -v "$cmd" >/dev/null || { echo "falta comando: $cmd" >&2; exit 1; }
done
[[ -x "$NATIVE_DRIVER" ]] || { echo "falta el driver nativo: $NATIVE_DRIVER" >&2; exit 1; }

# El binario es el único que embebe /workbench, y lo produce el arnés visual: no hay segundo build.
if [[ ! -x "$APP" ]]; then
  echo "falta el binario $APP; construilo con: just ui-review svelte-workbench" >&2
  exit 1
fi
if [[ -n "$(find "$ROOT/src" -type f -newer "$APP" -print -quit 2>/dev/null)" ]]; then
  echo "el binario $APP es más viejo que src/; reconstruilo con: just ui-review svelte-workbench" >&2
  exit 1
fi
# La ruta /workbench queda horneada en la configuración del binario (app.windows[].url de la
# pasada de ui-review), y el `cargo build` normal no la lleva: en este binario no hay otra fuente
# del literal. No es hermético y no pretende serlo: no prueba que el bundle embebido sea el de
# ahora (eso lo cubre la frescura contra src/ de arriba) ni que la ventana lo sirva bien — sólo
# distingue "construido con la ruta /workbench" de "construido para otra cosa".
if ! grep -aq '/workbench' "$APP" 2>/dev/null; then
  echo "el binario $APP no embebe la ruta /workbench: abriría una ventana que no es el workbench y el flujo fallaría en el primer elemento. Construilo con: just ui-review svelte-workbench" >&2
  exit 1
fi

TMP_ROOT=$(mktemp -d)
trap cleanup EXIT
setup_data_dir

# --- sway headless -------------------------------------------------------
export WLR_BACKENDS=headless WLR_RENDERER=pixman
# sway ata su socket IPC a $SWAYSOCK si ya está seteado: cada corrida arranca con los suyos.
unset SWAYSOCK WAYLAND_DISPLAY
before_wl="$(ls "$XDG_RUNTIME_DIR"/wayland-* 2>/dev/null | sort || true)"
cat >"$TMP_ROOT/sway.conf" <<CONF
output HEADLESS-1 resolution ${W}x${H}
output HEADLESS-1 scale 1
xwayland disable
for_window [title="camcraft"] border none
CONF
sway -c "$TMP_ROOT/sway.conf" >"$TMP_ROOT/sway.log" 2>&1 &
sway_pid=$!

sway_sock=""
wl_display=""
for _ in $(seq 1 100); do
  sway_sock="$(ls "$XDG_RUNTIME_DIR"/sway-ipc.*."$sway_pid".sock 2>/dev/null | head -1 || true)"
  wl_display=""
  while IFS= read -r sock; do
    [[ -z "$sock" ]] && continue
    if ! grep -qx "$sock" <<<"$before_wl"; then wl_display="$(basename "$sock")"; break; fi
  done < <(ls "$XDG_RUNTIME_DIR"/wayland-* 2>/dev/null | grep -v '\.lock$' | sort || true)
  [[ -n "$sway_sock" && -n "$wl_display" ]] && break
  sleep 0.1
done
if [[ -z "$sway_sock" || -z "$wl_display" ]]; then
  echo "sway no arrancó; ver $TMP_ROOT/sway.log" >&2
  exit 1
fi
export SWAYSOCK="$sway_sock" WAYLAND_DISPLAY="$wl_display" GDK_BACKEND=wayland

# --- puerto libre --------------------------------------------------------
# El puerto fijo dejaba que el arnés hablara con un WebDriver ya escuchando ahí: si el
# tauri-driver propio moría por la colisión, el poll de readiness igual aceptaba al ajeno.
port_in_use() { # puerto
  local port=$1
  if command -v ss >/dev/null 2>&1; then
    [[ -n "$(ss -ltnH "sport = :$port" 2>/dev/null || true)" ]]
  elif command -v lsof >/dev/null 2>&1; then
    lsof -ti "tcp:$port" >/dev/null 2>&1
  else
    (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null
  fi
}

pick_free_port() {
  local port
  for _ in $(seq 1 100); do
    port=$(( 20000 + RANDOM % 40000 ))
    if ! port_in_use "$port"; then
      printf '%s\n' "$port"
      return 0
    fi
  done
  return 1
}

listener_pids() { # puerto
  local port=$1
  if command -v ss >/dev/null 2>&1; then
    ss -ltnpH "sport = :$port" 2>/dev/null | grep -oE 'pid=[0-9]+' | cut -d= -f2 | sort -u || true
  elif command -v lsof >/dev/null 2>&1; then
    lsof -ti "tcp:$port" 2>/dev/null || true
  fi
}

# Sólo acepta el listener que abrió nuestro tauri-driver; sin ss ni lsof alcanza con que siga vivo.
driver_owns_port() {
  local pid pids
  if ! command -v ss >/dev/null 2>&1 && ! command -v lsof >/dev/null 2>&1; then
    kill -0 "$driver_pid" 2>/dev/null
    return
  fi
  pids=$(listener_pids "$PORT")
  [[ -n "$pids" ]] || return 1
  for pid in $pids; do
    [[ "$pid" == "$driver_pid" ]] && return 0
  done
  return 1
}

PORT=$(pick_free_port) || { echo "no se encontró un puerto libre para tauri-driver" >&2; exit 1; }
WD_BASE_URL="http://127.0.0.1:$PORT"

# --- tauri-driver --------------------------------------------------------
tauri-driver --port "$PORT" --native-driver "$NATIVE_DRIVER" >"$TMP_ROOT/tauri-driver.log" 2>&1 &
driver_pid=$!

ready=false
for _ in $(seq 1 200); do
  kill -0 "$driver_pid" 2>/dev/null || break
  if curl -sS "$WD_BASE_URL/status" 2>/dev/null | jq -e '.value.ready == true' >/dev/null 2>&1 \
    && driver_owns_port; then
    ready=true; break
  fi
  sleep 0.1
done
if [[ "$ready" != true ]]; then
  if ! kill -0 "$driver_pid" 2>/dev/null; then
    echo "tauri-driver ($driver_pid) terminó sin quedar listo en el puerto $PORT; no se crea sesión contra un WebDriver ajeno (ver $TMP_ROOT/tauri-driver.log)" >&2
  else
    echo "tauri-driver no quedó listo; ver $TMP_ROOT/tauri-driver.log" >&2
  fi
  exit 1
fi
if ! kill -0 "$driver_pid" 2>/dev/null; then
  echo "tauri-driver ($driver_pid) ya no está vivo en el puerto $PORT; no se crea sesión contra un WebDriver ajeno (ver $TMP_ROOT/tauri-driver.log)" >&2
  exit 1
fi

# La app la lanza tauri-driver con el entorno de este proceso, así que CAMCRAFT_DATA_DIR,
# CAMCRAFT_E2E_BOARD y CAMCRAFT_E2E_SCRIPT llegan al binario sin re-exportarlas.
session_payload=$(jq -cn --arg app "$APP" \
  '{capabilities: {alwaysMatch: {"tauri:options": {application: $app}}}}')
session=$(wd_call POST /session "$session_payload")
WD_SESSION_ID=$(jq -r '.value.sessionId // empty' <<<"$session")
if [[ -z "$WD_SESSION_ID" ]]; then
  echo "la sesión WebDriver no devolvió sessionId" >&2
  exit 1
fi
WD_SESSION_ACTIVE=1
export WD_SESSION_ID WD_SESSION_ACTIVE
echo "sesión WebDriver: $WD_BASE_URL/session/$WD_SESSION_ID"
echo "app: $APP  salida: ${W}x${H}  WAYLAND_DISPLAY=$WAYLAND_DISPLAY"

set -euo pipefail
# shellcheck disable=SC1090
source "$FLOW" "${FLOW_ARGS[@]}"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
