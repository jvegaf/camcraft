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

# La app corre contra el directorio aislado del arnés (`CAMCRAFT_DATA_DIR`), exportado al flujo
# como `CAMCRAFT_E2E_DATA_DIR`. La biblioteca de la corrida lleva datos de corte explícitos para
# la herramienta; el generador se niega a inventar un feed rate si faltan.
: "${CAMCRAFT_E2E_DATA_DIR:?board-flow necesita CAMCRAFT_E2E_DATA_DIR del arnés}"
# Única herramienta sembrada: la fresa de Ø0,135 mm (diámetro del golden de FlatCAM y del test
# `cam-cli ncc` del corpus) con la que B4 corta el contorno de la placa (`cutout` sobre `outline`).
CUTOUT_TOOL_ID=e2e-cutout-135
CUTOUT_DIAMETER=0.135
# allowance = −radio de la fresa: el centro de la fresa sigue exactamente el vector del contorno.
CUTOUT_MARGIN=$(awk -v d="$CUTOUT_DIAMETER" 'BEGIN { printf "-%.4f", d / 2 }')
TOOL_LIBRARY="$CAMCRAFT_E2E_DATA_DIR/tools.sqlite"

cam_cli() { # args…
  local bin="$ROOT/target/debug/cam-cli"
  if [[ -x "$bin" ]]; then
    "$bin" "$@"
  else
    (cd "$ROOT" && cargo run -q -p cam-cli -- "$@")
  fi
}

# Se siembra antes de cualquier formulario: OperationInspector lee `tool_library_tree` una sola
# vez en onMount, así que un refresh de WebDriver vuelve a consultar la biblioteca recién sembrada.
# Sembrado idempotente por presencia del id, no por existencia del archivo: una segunda corrida
# contra el mismo CAMCRAFT_DATA_DIR o una biblioteca con herramientas propias del llamador debe
# conservar sus tools y, aun así, recibir $CUTOUT_TOOL_ID si falta. `cam-cli tools list` imprime el
# nombre renderizado (no el id), así que se consulta el id exacto en las filas enlazadas de la
# biblioteca; una biblioteca inexistente o ilegible cuenta como «sin sembrar».
tool_seeded() {
  local found
  [[ -f "$TOOL_LIBRARY" ]] || return 1
  found=$(sqlite3 "$TOOL_LIBRARY" \
    "SELECT 1 FROM tool_entity e JOIN tool_geometry g ON g.id = e.tool_geometry_id
     WHERE g.id = '$CUTOUT_TOOL_ID' LIMIT 1;" 2>/dev/null) || return 1
  [[ -n "$found" ]]
}

if ! tool_seeded; then
  cam_cli tools add "$TOOL_LIBRARY" \
    --id "$CUTOUT_TOOL_ID" --diameter "$CUTOUT_DIAMETER" --number 1 --kind flat-end-mill \
    --feed 120 --plunge 25 --spindle 1000
  echo "board-flow: added $CUTOUT_TOOL_ID to $TOOL_LIBRARY" >&2
  wd_call POST "/session/$WD_SESSION_ID/refresh" '{}' >/dev/null
else
  echo "board-flow: skipped seeding; $TOOL_LIBRARY ya contiene $CUTOUT_TOOL_ID" >&2
fi

# Techo de espera de estado observable: POLLS × INTERVAL segundos, definido una sola vez.
POLLS=120
INTERVAL=0.1
# Sondeos iguales tras «Generate plan» (~2 s): el éxito no escribe estado en el Inspector, así que
# se declara estable cuando el texto deja de cambiar durante este número de sondeos.
PLAN_SETTLE_POLLS=20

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

# Tras sembrar y refrescar, esperar a que el workbench vuelva a estar montado.
wait_for css '#browser-tab-sources'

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

# property/<nombre> -> imprime el valor de la propiedad (vacío si el DOM devuelve null).
prop() { # id propiedad
  wd_call GET "/session/$WD_SESSION_ID/element/$1/property/$2" | jq -r '.value // empty'
}

# Fija un <select> por el `value` de su <option> y comprueba la lectura posterior.
# WebKitWebDriver responde a POST /element/<id>/value con typeahead sobre las etiquetas
# visibles de las opciones, no sobre su atributo `value`: por eso se toma `textContent` del
# option y se verifica el `value` efectivo del select. Si el typeahead no alcanza, se abre el
# select y se pulsa la opción; en los dos casos el valor leído decide si el paso fue real.
select_css() { # css valor
  local select_id option_id label got payload
  select_id=$(wd_find css "$1")
  option_id=$(wd_find css "$1 option[value=\"$2\"]")
  label=$(prop "$option_id" textContent)
  [[ -n "$label" ]] || { echo "board-flow: opción sin etiqueta: $1=$2" >&2; return 1; }
  payload=$(jq -cn --arg t "$label" '{text: $t, value: ($t | explode)}')
  wd_call POST "/session/$WD_SESSION_ID/element/$select_id/value" "$payload" >/dev/null
  got=$(prop "$select_id" value)
  if [[ "$got" != "$2" ]]; then
    wd_click "$select_id"
    wd_click "$option_id"
    got=$(prop "$select_id" value)
  fi
  if [[ "$got" != "$2" ]]; then
    echo "board-flow: no se pudo seleccionar $1=$2 (etiqueta «$label»): quedó «$got»" >&2
    return 1
  fi
}

# Escribe en un input/textarea con acciones de teclado reales: POST /element/<id>/value rellena
# la propiedad del DOM pero WebKit no despacha `input`, así que los `oninput` de Svelte no
# registran lo escrito y el formulario rechazaría los campos como vacíos.
type_keys() { # css texto
  local id payload
  id=$(wd_find css "$1")
  wd_click "$id"
  payload=$(jq -cn --arg t "$2" \
    '{actions: [{type: "key", id: "keyboard", actions: [$t | explode[] as $c | {type: "keyDown", value: ([$c] | implode)}, {type: "keyUp", value: ([$c] | implode)}]}]}')
  wd_call POST "/session/$WD_SESSION_ID/actions" "$payload" >/dev/null
}

# Texto de la sección Status del Inspector (el estado exacto que publica el backend).
inspector_status() {
  local id
  id=$(wd_find xpath '//section[.//h3[normalize-space()="Status"]]//div[contains(@class, "panelSection__body")]/div[1]')
  prop "$id" textContent
}

# Espera a que el texto del elemento cumpla la expresión regular y lo imprime.
poll_text() { # css regex
  local selector=$1 pattern=$2 i status id value
  for ((i = 1; i <= POLLS; i++)); do
    if wd_presence css "$selector" >/dev/null; then
      id=$(wd_find css "$selector")
      value=$(prop "$id" textContent)
      if grep -Eq "$pattern" <<<"$value"; then
        printf '%s\n' "$value"
        return 0
      fi
    else
      status=$?
      if (( status == 2 )); then return 2; fi
    fi
    sleep "$INTERVAL"
  done
  return 1
}

# Envía «Create toolpath» y espera un estado terminal del formulario: el Inspector pasa al
# toolpath creado o el atributo data-missing nombra los campos que faltaron.
submit_new_toolpath() {
  local id
  click_xpath '//button[normalize-space()="Create toolpath"]'
  wait_any \
    css '#inspector-toolpath-name' \
    css 'p[data-missing="new-toolpath"][role="alert"]'
  if wd_presence css 'p[data-missing="new-toolpath"][role="alert"]'; then
    id=$(wd_find css 'p[data-missing="new-toolpath"][role="alert"]')
    echo "board-flow: el formulario rechazó el toolpath: $(prop "$id" textContent)" >&2
    return 1
  fi
}

# `toolpath_add` actualiza `cam_operations`, pero no `document_status`, de donde la cinta toma
# `toolpathCount` para habilitar «Generate plan». `validate` en la consola no modifica el documento
# y refresca ese estado por la única vía que hoy ofrece la UI; deja la cinta en Home.
refresh_document_via_console() {
  click_xpath '//button[@role="tab" and normalize-space()="View"]'
  wait_for css '[role="tabpanel"][aria-label="View commands"]'
  click_css 'button[aria-label="Console"]'
  wait_for css 'div[role="dialog"][aria-label="Console"] [data-testid="console-textarea"]'
  type_keys 'div[role="dialog"][aria-label="Console"] [data-testid="console-textarea"]' 'validate'
  click_xpath '//div[@role="dialog" and @aria-label="Console"]//button[normalize-space()="Run"]'
  wait_gone css 'div[role="dialog"][aria-label="Console"] [data-testid="console-help"]'
  wait_for css 'div[role="dialog"][aria-label="Console"] [data-testid="console-entry"] pre[data-ok]'
  click_xpath '//div[@role="dialog" and @aria-label="Console"]//button[@aria-label="Close"]'
  wait_gone css 'div[role="dialog"][aria-label="Console"]'
  click_xpath '//button[@role="tab" and normalize-space()="Home"]'
  wait_for css '[role="tabpanel"][aria-label="Home commands"]'
}

# Pulsa «Generate plan» y espera un estado terminal observable. En rechazo, `refreshPlan` escribe
# `Error: …` en el Inspector; en éxito no escribe estado, así que se espera a que el estado se
# mantenga estable tras el clic. Devuelve el estado terminal leído.
generate_plan_and_wait() {
  local before=$1 title cur stable=0 i
  title=$(title_or_enabled 'Generate plan') || return 1
  [[ "$title" == "enabled" ]] || { echo "board-flow: Generate plan no habilitado: $title" >&2; return 1; }
  click_css 'button[aria-label="Generate plan"]'
  for ((i = 1; i <= POLLS; i++)); do
    cur=$(inspector_status)
    if [[ "$cur" == Error:* ]]; then
      printf '%s\n' "$cur"
      return 0
    fi
    if [[ "$cur" != "$before" ]]; then
      before=$cur
      stable=0
    else
      stable=$((stable + 1))
      if (( stable >= PLAN_SETTLE_POLLS )); then
        printf '%s\n' "$cur"
        return 0
      fi
    fi
    sleep "$INTERVAL"
  done
  echo "board-flow: timeout esperando el estado de Generate plan" >&2
  return 1
}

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

# --- B4: crear un toolpath, generar el plan y capturar overlay, G-code y simulación 3D ---------
# `validate` en el paso 17 ya refrescó `document_status` a 0 toolpaths. Sobre `outline` (dos
# contornos cerrados) se crea un `cutout` con la fresa sembrada `$CUTOUT_TOOL_ID` (Ø$CUTOUT_DIAMETER
# mm, feed 120 / plunge 25 / spindle 1000) y margin `$CUTOUT_MARGIN` (−radio): es la configuración
# que el generador de esta placa sí resuelve sin rechazo del kernel, a diferencia de `isolation`
# (`the tool does not fit`), de `non_copper_clear` desde el formulario (`layerId` no puede citar
# `copper_top` y `outline` a la vez) y de `cutout` con margin 0 (`an arc radius would collapse`).
# Este paso debe producir un plan real: si el backend rechaza la generación, el motivo literal se
# guarda en `18_plan_overlay_reason.txt` y el flujo falla (los rechazos de isolation/NCC que
# motivaron esta configuración son casos de investigación documentados en el README, no este paso).
click_xpath '//button[@data-layer-visibility="outline"]/following-sibling::button'
wait_for css 'form[data-layer-form="outline"]'
wait_for css '#new-toolpath-operation option'
select_css '#new-toolpath-operation' 'cutout'
select_css '#new-toolpath-tool' "$CUTOUT_TOOL_ID"
type_keys '#new-toolpath-name' 'board_outline'
# allowance = −radio deja el centro de la fresa exactamente sobre el vector (offset 0), sin
# colapsar los arcos pequeños del contorno de esta placa.
type_keys '#param-margin' "$CUTOUT_MARGIN"
select_css '#param-tabs' 'none'
select_css '#param-tab_kind' 'straight'
type_keys '#param-pass_depth' '0.5'
type_keys '#param-cut_depth' '1.6'
select_css '#param-cut_interiors' 'false'
submit_new_toolpath
wait_for css '#inspector-toolpath-name'
refresh_document_via_console
plan_status=$(generate_plan_and_wait "$(inspector_status)")
if [[ "$plan_status" == Error:* || "$plan_status" == *toolpath_generate_failed* ]]; then
  {
    echo "status: $plan_status"
    echo "generated: none"
  } >"$CAPTURES/18_plan_overlay_reason.txt"
  echo "board-flow: Generate plan rechazó la generación: $plan_status" >&2
  exit 1
fi
{
  echo "status: $plan_status"
  echo "generated: cutout (board_outline, $CUTOUT_TOOL_ID, Ø$CUTOUT_DIAMETER mm, margin $CUTOUT_MARGIN mm)"
} >"$CAPTURES/18_plan_overlay_reason.txt"

# 18_plan_overlay.png — cinta Home y pestaña Sources limpias, con el estado del plan en el
# Inspector: superposición de movimientos si se generó, o el rechazo literal del backend.
click_css '#browser-tab-sources'
wait_for css '#browser-tab-sources[aria-selected="true"]'
click_xpath '//button[@role="tab" and normalize-space()="Home"]'
wait_for css '[role="tabpanel"][aria-label="Home commands"]'
wd_screenshot "$CAPTURES/18_plan_overlay.png"

# 19_code_editor.png — View → Code editor: fijar explícitamente el post grbl, refrescar el
# programa y capturar el G-code emitido; el post registrado se lee del select, no se supone.
click_xpath '//button[@role="tab" and normalize-space()="View"]'
wait_for css '[role="tabpanel"][aria-label="View commands"]'
click_css 'button[aria-label="Code editor"]'
wait_for css 'div[role="dialog"][aria-label="Code editor"]'
wait_gone xpath '//div[@role="dialog" and @aria-label="Code editor"]//p[contains(., "Reading the program")]'
wait_for css 'select#post-selector'
select_css '#post-selector' 'builtin:grbl'
recorded_post=$(prop "$(wd_find css 'select#post-selector')" value)
[[ "$recorded_post" == 'builtin:grbl' ]] || { echo "board-flow: post inesperado: $recorded_post" >&2; exit 1; }
click_css 'button[aria-label="Refresh program"]'
wait_any \
  css 'div[role="dialog"][aria-label="Code editor"] [data-testid="program-text"]' \
  css 'div[role="dialog"][aria-label="Code editor"] p[aria-live="assertive"]'
wd_screenshot "$CAPTURES/19_code_editor.png"
program_lines=0
if wd_presence css 'div[role="dialog"][aria-label="Code editor"] [data-testid="program-text"]'; then
  program_lines=$(prop "$(wd_find css 'div[role="dialog"][aria-label="Code editor"] [data-testid="program-text"]')" textContent | grep -c '[^[:space:]]' || true)
fi
if (( program_lines == 0 )); then
  echo "board-flow: el post $recorded_post no emitió G-code" >&2
  exit 1
fi

# 20_simulation_3d.png — View → 3D Area: esperar el estado terminal. Un stats «N moves · …»
# (incluso con N = 0) es una superficie proyectada y se registra verbatim; «refused» sólo si el
# diálogo muestra el rechazo literal del backend (`code: message`).
click_xpath '//div[@role="dialog" and @aria-label="Code editor"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="Code editor"]'
click_css 'button[aria-label="3D Area"]'
wait_for css 'div[role="dialog"][aria-label="3D simulation"]'
wait_gone xpath '//div[@role="dialog" and @aria-label="3D simulation"]//p[contains(., "Simulating")]'
sim_text=$(poll_text 'div[role="dialog"][aria-label="3D simulation"] p' '^[0-9]+ moves ·|^[a-z_]+: ')
if [[ "$sim_text" =~ ^[0-9]+[[:space:]]moves[[:space:]]· ]]; then
  sim_stats=$sim_text
else
  echo "board-flow: la simulación 3D se rechazó: $sim_text" >&2
  sim_stats="refused: $sim_text"
fi
wd_screenshot "$CAPTURES/20_simulation_3d.png"
{
  echo "gcode: $program_lines lines in pre[data-testid=\"program-text\"] ($recorded_post)"
  echo "simulation: $sim_stats"
} >>"$CAPTURES/18_plan_overlay_reason.txt"

# Cerrar el diálogo y dejar la cinta en Home con la pestaña Sources seleccionada.
click_xpath '//div[@role="dialog" and @aria-label="3D simulation"]//button[@aria-label="Close"]'
wait_gone css 'div[role="dialog"][aria-label="3D simulation"]'
click_xpath '//button[@role="tab" and normalize-space()="Home"]'
wait_for css '[role="tabpanel"][aria-label="Home commands"]'
click_css '#browser-tab-sources'
wait_for css '#browser-tab-sources[aria-selected="true"]'
