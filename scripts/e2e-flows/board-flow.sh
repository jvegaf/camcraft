#!/usr/bin/env bash
# Recorrido e2e sobre la ventana Tauri real, comparando cada estado con los goldens de FlatCAM.
#
#   XDG_RUNTIME_DIR=$(mktemp -d) \
#     CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple \
#     scripts/e2e-webdriver.sh run scripts/e2e-flows/board-flow.sh
#
# Se ejecuta dentro de `scripts/e2e-webdriver.sh run` (source): los helpers `wd_*` ya están
# definidos y la sesión vive en ese proceso. Cada captura va a `fixtures/e2e/camcraft/` con el
# nombre del golden que pretende replicar; cuando el producto no puede realizar un paso, el flujo
# captura el estado alcanzado y la laguna queda documentada en el README y en el informe, sin
# inventar ninguna imagen.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CAPTURES="$ROOT/fixtures/e2e/camcraft"
mkdir -p "$CAPTURES"

# Techo de espera de estado observable: POLLS × INTERVAL segundos, definido una sola vez.
POLLS=120
INTERVAL=0.1

# Los clics no se siguen con sleeps fijos sino con el estado observable que el clic debe producir.
# `wd_find` devuelve distinto cero tanto si el selector no matchea como si WebDriver falló; esta
# sonda separa ambos casos para que un error de sesión/driver nunca se lea como ausencia del
# elemento. Sale 0 si lo encontró, 1 si «no such element» y 2 si hubo otro error de WebDriver.
wd_presence() { # css|xpath valor
  local using=$1 value=$2 out
  if out=$(wd_find "$using" "$value" 2>&1); then return 0; fi
  # wd_call escribe `.value.message // .value.error` en stderr (y el cuerpo completo en un HTTP
  # no-2xx); la spec W3C usa `no such element` únicamente cuando el selector no matchea nada.
  if ! grep -Eq 'no such element' <<<"$out"; then
    echo "board-flow: fallo de WebDriver en $using: $value: ${out//$'\n'/ }" >&2
    return 2
  fi
  return 1
}

# Un único bucle de polling parametrizado en la presencia deseada.
poll_element() { # presente|ausente css|xpath valor
  local want=$1 using=$2 value=$3 i status
  for ((i = 1; i <= POLLS; i++)); do
    if wd_presence "$using" "$value" >/dev/null; then
      if [[ "$want" == presente ]]; then return 0; fi
    else
      status=$?
      if (( status == 2 )); then return 2; fi
      if [[ "$want" == ausente ]]; then return 0; fi
    fi
    sleep "$INTERVAL"
  done
  if [[ "$want" == presente ]]; then
    echo "board-flow: timeout esperando $using: $value" >&2
  else
    echo "board-flow: timeout esperando que desaparezca $using: $value" >&2
  fi
  return 1
}

wait_for()  { poll_element presente "$@"; }
wait_gone() { poll_element ausente "$@"; }

# Espera a que aparezca cualquiera de los selectores (pares css|xpath valor): permite exigir un
# estado terminal del diálogo sin depender de qué rama (contenido, error o rechazo) se alcanzó.
wait_any() {
  local -a specs=("$@")
  local using value i k status
  if (( ${#specs[@]} < 2 || ${#specs[@]} % 2 != 0 )); then
    echo "board-flow: wait_any necesita pares css|xpath valor" >&2
    return 2
  fi
  for ((i = 1; i <= POLLS; i++)); do
    for ((k = 0; k < ${#specs[@]}; k += 2)); do
      using=${specs[k]}
      value=${specs[k + 1]}
      if wd_presence "$using" "$value" >/dev/null; then
        return 0
      else
        # `$?` se lee dentro del `else`: tras un `if` sin rama verdadera, bash devuelve 0 y el
        # fallo de WebDriver (2) se perdería.
        status=$?
        if (( status == 2 )); then return 2; fi
      fi
    done
    sleep "$INTERVAL"
  done
  echo "board-flow: timeout esperando alguno de: ${specs[*]}" >&2
  return 1
}

click_css()   { wd_click "$(wd_find css "$1")"; }
click_xpath() { wd_click "$(wd_find xpath "$1")"; }

# aria-label -> imprime el `title` del botón deshabilitado (motivo), o `enabled` si está activo.
# Un RibbonCommand habilitado no lleva atributo `title`; un botón deshabilitado sin motivo sigue
# siendo un fallo, igual que un error de WebDriver o un botón ausente.
title_or_enabled() {
  local id resp title disabled
  if ! id=$(wd_find css "button[aria-label=\"$1\"]"); then
    echo "board-flow: no se encontró button[aria-label=\"$1\"]" >&2
    return 1
  fi
  resp=$(wd_call GET "/session/$WD_SESSION_ID/element/$id/attribute/title")
  # WebKitWebDriver devuelve {"value":""} (no null) cuando el atributo `title` no existe.
  title=$(jq -r '.value // empty' <<<"$resp")
  if [[ -n "$title" ]]; then
    printf '%s\n' "$title"
    return 0
  fi
  resp=$(wd_call GET "/session/$WD_SESSION_ID/element/$id/property/disabled")
  disabled=$(jq -r '.value // empty' <<<"$resp")
  if [[ "$disabled" == "true" ]]; then
    echo "board-flow: button[aria-label=\"$1\"] está deshabilitado sin atributo title" >&2
    return 1
  fi
  printf '%s\n' 'enabled'
}

# 01_gerber_x11.png — tablero sembrado, las 8 capas en el Browser y la cinta Home.
wait_for css '#browser-tab-sources'
wait_for css '[data-layer-visibility="copper_top"]'
wd_screenshot "$CAPTURES/01_gerber_x11.png"

# step1-ncc.png — pestaña Toolpaths: hoy no hay ningún objeto NCC (el backend no genera plan).
click_css '#browser-tab-toolpaths'
wait_for css '#browser-tab-toolpaths[aria-selected="true"]'
wait_for css '[data-empty="toolpaths"]'
wd_screenshot "$CAPTURES/step1-ncc.png"

# 03_clearing_top.png — cinta Home con «Generate plan» deshabilitado (sin toolpaths en el tablero
# sembrado), «Layers» y «Origin» habilitados, y la fila de cobre superior seleccionada (muestra el
# formulario de propiedades de la capa). El motivo del deshabilitado vive en el atributo `title`
# del botón; WebKit no pinta ese tooltip nativo en la captura, así que se recoge literalmente del
# DOM junto a la imagen, marcando los botones activos como `enabled`.
click_css '#browser-tab-sources'
wait_for css '#browser-tab-sources[aria-selected="true"]'
click_xpath '//button[@data-layer-visibility="copper_top"]/following-sibling::button'
wait_for css 'form[data-layer-form="copper_top"]'
# Cada sondeo se captura en su propia asignación con `|| exit`: dentro de `echo` o de una command
# substitution, un fallo no abortaría el flujo y dejaría un motivo vacío.
generate_plan_title=$(title_or_enabled 'Generate plan') || exit
layers_title=$(title_or_enabled 'Layers') || exit
origin_title=$(title_or_enabled 'Origin') || exit
{
  echo "Generate plan: $generate_plan_title"
  echo "Layers: $layers_title"
  echo "Origin: $origin_title"
} >"$CAPTURES/03_clearing_top_reason.txt"
wd_screenshot "$CAPTURES/03_clearing_top.png"

# 05_cncjob_top.png — View → Code editor (ProgramWindow). Lee `cam_program`: hoy muestra la
# negativa del backend en lugar del G-code del golden.
click_xpath '//button[@role="tab" and normalize-space()="View"]'
wait_for css '[role="tabpanel"][aria-label="View commands"]'
click_css 'button[aria-label="Code editor"]'
wait_for css 'div[role="dialog"][aria-label="Code editor"]'
wait_gone xpath '//div[@role="dialog" and @aria-label="Code editor"]//p[contains(., "Reading the program")]'
# Sólo se captura cuando el diálogo ya renderizó un estado terminal: G-code, rechazo del
# post-procesador, error de lectura o «No program read yet.».
wait_any \
  css 'div[role="dialog"][aria-label="Code editor"] [data-testid="program-text"]' \
  css 'div[role="dialog"][aria-label="Code editor"] p[aria-live="assertive"]' \
  css 'div[role="dialog"][aria-label="Code editor"] p[role="alert"]' \
  xpath '//div[@role="dialog" and @aria-label="Code editor"]//p[normalize-space()="No program read yet."]'
wd_screenshot "$CAPTURES/05_cncjob_top.png"

# 07_top_cnc_3d.png — View → 3D Area (SimulationWindow): malla vacía (0 movimientos) porque no
# existe programa CNC generado.
click_xpath '//div[@role="dialog" and @aria-label="Code editor"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="Code editor"]'
click_css 'button[aria-label="3D Area"]'
wait_for css 'div[role="dialog"][aria-label="3D simulation"]'
wait_gone xpath '//div[@role="dialog" and @aria-label="3D simulation"]//p[contains(., "Simulating")]'
# Estado terminal: malla proyectada con sus estadísticas o párrafo de rechazo.
wait_any \
  css 'div[role="dialog"][aria-label="3D simulation"] svg[aria-label="Projected surface"]' \
  xpath '//div[@role="dialog" and @aria-label="3D simulation"]/div[2]/p[not(contains(., "Simulating"))]'
wd_screenshot "$CAPTURES/07_top_cnc_3d.png"

# 10_bottom_clearing.png — caras superiores ocultadas con los controles de ojo del Browser, para
# dejar visible el cobre inferior como en el golden.
click_xpath '//div[@role="dialog" and @aria-label="3D simulation"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="3D simulation"]'
for layer in copper_top outline silk_top; do
  click_css "button[data-layer-visibility=\"$layer\"]"
  wait_for css "button[data-layer-visibility=\"$layer\"][aria-pressed=\"false\"]"
done
# Volver a Home deja la cinta distinta de la de `menu-view.png` (la View ya estaba activa al
# cerrar la ventana de simulación) y muestra «Generate plan» deshabilitado junto al cobre
# inferior visible.
click_xpath '//button[@role="tab" and normalize-space()="Home"]'
wait_for css '[role="tabpanel"][aria-label="Home commands"]'
wd_screenshot "$CAPTURES/10_bottom_clearing.png"

# menu-view.png — cinta View abierta, con el estado de capas del paso anterior.
click_xpath '//button[@role="tab" and normalize-space()="View"]'
wait_for css '[role="tabpanel"][aria-label="View commands"]'
wd_screenshot "$CAPTURES/menu-view.png"

# 11_drills.png — Browser con la capa de taladros visible y seleccionada (muestra sus propiedades).
wait_for css 'button[data-layer-visibility="drill"][aria-pressed="true"]'
click_xpath '//button[@data-layer-visibility="drill"]/following-sibling::button'
wait_for css 'form[data-layer-form="drill"]'
wd_screenshot "$CAPTURES/11_drills.png"

# 12_flow2_complete.png — estado final del recorrido: se restauran todas las capas desde View y se
# encuadra el tablero, conservando la selección de taladros en el Browser.
click_css 'button[aria-label="Show all layers"]'
wait_for css 'button[data-layer-visibility="copper_top"][aria-pressed="true"]'
wait_for css 'button[data-layer-visibility="outline"][aria-pressed="true"]'
wait_for css 'button[data-layer-visibility="silk_top"][aria-pressed="true"]'
click_css 'button[aria-label="Zoom fit"]'
click_xpath '//button[@role="tab" and normalize-space()="Home"]'
wait_for css '[role="tabpanel"][aria-label="Home commands"]'
wd_screenshot "$CAPTURES/12_flow2_complete.png"

# 14_layers_dialog.png — Home → Layers abre el diálogo con la lista de capas del documento.
# Se espera a que `cam_context` publique las filas (el diálogo arranca en «Loading layers…»).
click_css 'button[aria-label="Layers"]'
wait_for css 'div[role="dialog"][aria-label="Layers"]'
wait_for css 'div[role="dialog"][aria-label="Layers"] [role="list"][aria-label="Document layers"] [data-layer-row]'
wait_gone xpath '//div[@role="dialog" and @aria-label="Layers"]//p[contains(., "Loading layers from cam_context")]'
wd_screenshot "$CAPTURES/14_layers_dialog.png"
click_xpath '//div[@role="dialog" and @aria-label="Layers"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="Layers"]'

# 15_origin_dialog.png — Home → Origin muestra el origen actual (Bottom left) y las tres esquinas.
click_css 'button[aria-label="Origin"]'
wait_for css 'div[role="dialog"][aria-label="Origin"]'
wait_for css 'div[role="dialog"][aria-label="Origin"] [data-testid="origin-current"]'
wait_for css 'div[role="dialog"][aria-label="Origin"] [role="group"][aria-label="Origin corners"] button'
wd_screenshot "$CAPTURES/15_origin_dialog.png"
click_xpath '//div[@role="dialog" and @aria-label="Origin"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="Origin"]'

# 16_two_sided_dialog.png — Home → 2-Sided con el marco de alineación (±25, ±20, Ø0,3 mm) y
# «Reflect in X», sin ejecutar ninguna de las dos acciones (dejaría el documento cambiado).
click_css 'button[aria-label="2-Sided"]'
wait_for css 'div[role="dialog"][aria-label="2-Sided"]'
wait_for css 'div[role="dialog"][aria-label="2-Sided"] section[aria-label="Alignment frame"] input[type="number"]'
wait_for css 'div[role="dialog"][aria-label="2-Sided"] section[aria-label="Reflect in X"] button'
wd_screenshot "$CAPTURES/16_two_sided_dialog.png"
click_xpath '//div[@role="dialog" and @aria-label="2-Sided"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="2-Sided"]'

# 17_console.png — View → Console: primero el estado de ayuda con el log vacío, luego se escribe
# `validate` (no modifica el documento), se ejecuta y se captura con la entrada del informe visible.
click_xpath '//button[@role="tab" and normalize-space()="View"]'
wait_for css '[role="tabpanel"][aria-label="View commands"]'
click_css 'button[aria-label="Console"]'
wait_for css 'div[role="dialog"][aria-label="Console"]'
wait_for css 'div[role="dialog"][aria-label="Console"] [data-testid="console-help"]'
click_css 'div[role="dialog"][aria-label="Console"] [data-testid="console-textarea"]'
wd_type "$(wd_find css 'div[role="dialog"][aria-label="Console"] [data-testid="console-textarea"]')" 'validate'
click_xpath '//div[@role="dialog" and @aria-label="Console"]//button[normalize-space()="Run"]'
wait_gone css 'div[role="dialog"][aria-label="Console"] [data-testid="console-help"]'
wait_for css 'div[role="dialog"][aria-label="Console"] [data-testid="console-entry"] pre[data-ok]'
wd_screenshot "$CAPTURES/17_console.png"
click_xpath '//div[@role="dialog" and @aria-label="Console"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="Console"]'
# Devolver la cinta a Home, como al cerrar el paso 12.
click_xpath '//button[@role="tab" and normalize-space()="Home"]'
wait_for css '[role="tabpanel"][aria-label="Home commands"]'
