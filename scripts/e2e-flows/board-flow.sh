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

# Espera a que un selector aparezca; los clics no se siguen con sleeps fijos sino con el estado
# observable que el clic debe producir.
wait_for() { # css|xpath valor
  local using=$1 value=$2 i
  for i in $(seq 1 120); do
    if wd_find "$using" "$value" >/dev/null 2>&1; then return 0; fi
    sleep 0.1
  done
  echo "board-flow: timeout esperando $using: $value" >&2
  return 1
}

wait_gone() { # css|xpath valor
  local using=$1 value=$2 i
  for i in $(seq 1 120); do
    if ! wd_find "$using" "$value" >/dev/null 2>&1; then return 0; fi
    sleep 0.1
  done
  echo "board-flow: timeout esperando que desaparezca $using: $value" >&2
  return 1
}

click_css()   { wd_click "$(wd_find css "$1")"; }
click_xpath() { wd_click "$(wd_find xpath "$1")"; }

title_of() { # aria-label -> imprime el atributo title del elemento
  local id
  id=$(wd_find css "button[aria-label=\"$1\"]")
  wd_call GET "/session/$WD_SESSION_ID/element/$id/attribute/title" | jq -r '.value // ""'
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

# 03_clearing_top.png — cinta Home con «Generate plan» deshabilitado y la fila de cobre superior
# seleccionada (muestra el formulario de propiedades de la capa). El motivo del deshabilitado vive
# en el atributo `title` del botón; WebKit no pinta ese tooltip nativo en la captura, así que se
# recoge literalmente del DOM junto a la imagen.
click_css '#browser-tab-sources'
wait_for css '#browser-tab-sources[aria-selected="true"]'
click_xpath '//button[@data-layer-visibility="copper_top"]/following-sibling::button'
wait_for css 'form[data-layer-form="copper_top"]'
{
  echo "Generate plan: $(title_of 'Generate plan')"
  echo "Layers: $(title_of 'Layers')"
  echo "Origin: $(title_of 'Origin')"
} >"$CAPTURES/03_clearing_top_reason.txt"
wd_screenshot "$CAPTURES/03_clearing_top.png"

# 05_cncjob_top.png — View → Code editor (ProgramWindow). Lee `cam_program`: hoy muestra la
# negativa del backend en lugar del G-code del golden.
click_xpath '//button[@role="tab" and normalize-space()="View"]'
wait_for css '[role="tabpanel"][aria-label="View commands"]'
click_css 'button[aria-label="Code editor"]'
wait_for css 'div[role="dialog"][aria-label="Code editor"]'
wait_gone xpath '//div[@role="dialog" and @aria-label="Code editor"]//p[contains(., "Reading the program")]'
wd_screenshot "$CAPTURES/05_cncjob_top.png"

# 07_top_cnc_3d.png — View → 3D Area (SimulationWindow): malla vacía (0 movimientos) porque no
# existe programa CNC generado.
click_xpath '//div[@role="dialog" and @aria-label="Code editor"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="Code editor"]'
click_css 'button[aria-label="3D Area"]'
wait_for css 'div[role="dialog"][aria-label="3D simulation"]'
wait_gone xpath '//div[@role="dialog" and @aria-label="3D simulation"]//p[contains(., "Simulating")]'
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
# cerrar la ventana de simulación) y muestra el botón deshabilitado «Generate plan» junto al cobre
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
