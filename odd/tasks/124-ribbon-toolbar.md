# 124 — la top bar pasa a ser un ribbon toolbar con pestañas

Hoy la barra superior es una fila pasiva de 48 px: marca, nombre del proyecto, el buscador de comandos
al medio y acciones sueltas a la derecha. El pedido del owner es convertirla en un **ribbon toolbar** que
exponga los comandos reales del workbench agrupados. Dirección elegida en el canvas: **02 · Ribbon con
pestañas, 96 px colapsable** (`design/ribbon-toolbar/02-tabbed-ribbon.html`). Estado: `delivered`.

- `src/lib/components/atoms/RibbonCommand.svelte`
- `src/lib/components/atoms/RibbonTab.svelte`
- `src/lib/components/molecules/RibbonGroup.svelte`
- `src/lib/components/molecules/RibbonTabs.svelte`
- `src/lib/components/organisms/RibbonToolbar.svelte`
- `odd/tasks/124-ribbon-toolbar.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src/lib/components/atoms/` — `RibbonCommand.svelte`, `RibbonTab.svelte` (+ tests, `index.ts`, `icons.ts`)
- `src/lib/components/molecules/` — `RibbonGroup.svelte`, `RibbonTabs.svelte` (+ tests, `index.ts`)
- `src/lib/components/organisms/` — `RibbonToolbar.svelte` (reemplaza `TopBar.svelte`), remoción de `ToolRail.svelte` (+ tests, `index.ts`)
- `src/lib/components/molecules/CommandSearch.svelte` (+ test) — si el ribbon necesita otra densidad
- `src/lib/ds/` — `primitives.ts` (recipes), `catalog.ts`, `inventory.generated.ts`, `inventory.ts`
- `src/app.css` — custom properties de altura de cromo
- `src/routes/+page.svelte`, `src/routes/workbench/+page.svelte` (+ tests), `src/lib/components/organisms/ViewportHud.svelte`, `src/lib/ds/templates.ts`
- `fixtures/ui/manifest.json`, `fixtures/ui/floating-shell.png` — **no se tocan**: cubren el shell egui, no el Svelte (ver L9).- `design/system.md`, `design/ribbon-toolbar/*`
- `odd/tasks/124-ribbon-toolbar.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (el pedido, verbatim).** «Vamos a darle una vueltecita a lo que es la top bar del aplicación.
  Actualmente tenemos una tor sencilla, ¿vale? Con un buscador en el medio, y tal. Entonces hay que
  modificarla para que sea una ribon toolbar». Lo que existe hoy es una fila de 48 px con el buscador
  centrado; lo que se pide es un ribbon con los comandos agrupados.
- **S2 (la forma elegida, verbatim del canvas).** «02 · Ribbon con pestañas, 96 px colapsable». Dos filas:
  franja de pestañas de **32 px** y banda de comandos de **64 px**; colapsada, **34 px**. La pestaña activa
  y el colapso son estado local del organismo (no se persisten en esta ficha: `update_settings` es una
  superficie aparte que nadie pidió acá).
- **S3 (descomposición Atomic Design, no un monolito).** Cada pieza se clasifica antes de crearse y vive en
  el directorio de su capa, con su test, su export en el barrel, su recipe en `src/lib/ds/primitives.ts` y
  su entrada en `catalog.ts`:
  - **átomos** `RibbonCommand` (un comando: icono + label + razón visible cuando está deshabilitado, sin
    estado ni imports de la app) y `RibbonTab` (una pestaña, sin lógica de selección propia);
  - **moléculas** `RibbonGroup` (compone `RibbonCommand`s + el rótulo del grupo) y `RibbonTabs` (compone
    `RibbonTab`s, recibe `active` y reporta `onselect`, sin llamadas a Tauri);
  - **organismo** `RibbonToolbar` (identidad, pestañas, banda, buscador y acciones; es el único que lee
    `workbenchState`, aplica y guarda el tema y dispara los handlers de la página);
  - **pages** siguen siendo `src/routes/+page.svelte` y `src/routes/workbench/+page.svelte`, que solo
    cambian el import y el tag.
    El átomo `Button`/`IconButton` existente no se duplica: se reusa donde encaje y `RibbonCommand` cubre la
    densidad del ribbon.
- **S4 (catálogo e inventario no se editan a mano).** `inventory.generated.ts` solo lo escribe
  `pnpm ds:inventory`; `catalog.ts` lleva una entrada por componente inventariado y `catalog.test.ts` fija
  el largo del inventario derivado. **Defecto de línea base descubierto acá:** los cinco componentes
  `ToolLibrary{Detail,Page,Panel,Preview,Tree}` ya están commiteados y con tests, pero `catalog.ts` e
  `inventory.generated.ts` no los registran (el inventario commiteado declara 20 componentes sobre 25
  archivos reales). Se reconcilia en T0, antes de agregar nada.
- **S5 (la copia exacta que ya existe, sin inventar).** `New`, `Open`, `Save`, `Save as`, `Import`,
  `Layers`, `Origin`, `Generate plan`, `Theme`, `Settings`, `Home`, `Camcraft`, `Current project`,
  `Search command`, `Search command, layer or operation…`, `Collapse ribbon`,
  `Expand ribbon`. `Settings` ahora vive como comando con label del grupo `App` en la banda y como
  comando mini de la fila colapsada. Razones, verbatim:
  `— not available yet: the layer tree is not wired.`,
  `— not available yet: the setup origin is not wired.`,
  `— not available yet: the backend does not expose plan generation.`, `Search not available yet`.
- **S6 (una sola fuente para la altura del cromo).** Hoy `TopBar.svelte` fija `h: '48px'` y **cuatro**
  consumidores compensan el complemento a mano: `src/routes/+page.svelte` `top: '48px'`,
  `src/lib/components/organisms/ToolRail.svelte` `top: '64px'`, `ViewportHud.svelte` `top: '64px'` y
  `src/lib/ds/templates.ts` `viewport.top = '52px'`. Después de esta ficha no queda ningún literal de
  altura de cromo suelto: el ribbon, los floats del browser/inspector, el HUD y el viewport del template
  leen una sola fuente, y el colapso los mueve a todos juntos.
- **S7 (lo que no se puede romper).** El tema se aplica **y se guarda** con `saveThemePreference` (con su
  camino de error `Error: could not save the theme (…)` en el status); `Current project` sigue mostrando el
  nombre y el `•` cuando el documento está dirty; el ribbon sigue siendo el landmark `header`
  (`role="banner"`); un comando sin comando detrás se dibuja `disabled` con su razón en el DOM, nunca un
  click que no hace nada ni un `⌘K` que promete un acelerador inexistente; `:focus-visible` con `sel` y
  `prefers-reduced-motion` respetado.
- **S8 (cierre con evidencia, no con afirmaciones).** `pnpm test`, `pnpm check` y `pnpm lint` en verde;
  `fixtures/ui/floating-shell.png` regenerado con `scripts/ui-review-sway.sh` (o su reemplazo) junto con la
  descripción de la top bar en `fixtures/ui/manifest.json`; `design/system.md` describe el ribbon en
  «Componentes»; INDEX actualizado; verificador independiente por **Risk: item 3**.

## Tasks

| ID  | Tarea                                                                                                                                                       | Specs                  | Ruta   | Commit              |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------- | ------ | ------------------- |
| T0  | Desbloqueo: registrar en `catalog.ts` y en el inventario los cinco `ToolLibrary*` ya commiteados y ajustar la aserción de largo                             | S4                     | worker | `25f924b`           |
| T1  | Átomos `RibbonCommand` y `RibbonTab`: recipes, tests, barrels, catálogo                                                                                     | S3, S5                 | worker | `f885b63`           |
| T2  | Moléculas `RibbonGroup` y `RibbonTabs`: recipes, tests, barrels, catálogo                                                                                   | S3, S5                 | worker | `f885b63`           |
| T3  | Organismo `RibbonToolbar` (identidad, pestaña Home, grupos File/Job/Workspace, buscador, tema y settings) reemplazando `TopBar` en las dos rutas, expandido | S1, S2, S3, S5, S6, S7 | worker | `9a07f63`           |
| T4  | Colapso 96 → 34 px: `--ribbon-h` en `app.css`, atributo en la raíz del workbench y todos los consumidores siguiendo                                         | S2, S6                 | worker | `9a07f63`           |
| T5  | Absorber la tool rail en el ribbon (`Import`, `Layers`, `Origin`, `Generate plan`) y borrar `ToolRail` con su test                                          | S3, S5, S7             | worker | `b38e911`           |
| T6  | Cierre: fixtures visuales, `design/system.md`, INDEX, verificador independiente                                                                             | S8                     | parent | `42700e1`, `11c577c` |
| T7  | Deltas de diseño: `Settings` pasa a comando del grupo `App` (banda) y a comando mini (colapsado); se borra la píldora pasiva `Floating layout` | S5 | worker | `c00a9ea`            |

## Log

- **L1 (pedido del owner, verbatim).** «Vamos a darle una vueltecita a lo que es la top bar del aplicación.
  Actualmente tenemos una tor sencilla, ¿vale? Con un buscador en el medio, y tal. Entonces hay que
  modificarla para que sea una ribon toolbar».
- **L2 (alcance acordado antes de diseñar).** Dos decisiones del owner: (a) resincronizar `design/system.md`
  contra los tokens reales antes de diseñar —hecho en el mismo turno: `camcraft.preset.ts` como autoridad,
  `primitives.ts`, `templates.ts`, `app.css`, `panda.config.ts` y `tokens.d.ts` como fuentes; (b) explorar
  **tres** direcciones distintas en el canvas en vez de ir directo a una: `01-compact-row`,
  `02-tabbed-ribbon`, `03-dense-icon-strip` en `design/ribbon-toolbar/`.
- **L3 (elección del owner, verbatim).** «02 · Ribbon con pestañas, 96 px colapsable». Se implementa esa.
  El artboard advierte dos cosas que esta ficha asume: (a) con **8 comandos reales** la banda se ve
  mayormente vacía —se llena recién cuando existan capas, origen y generación de plan—; (b) las pestañas
  `Board` y `View` del artboard son **estructura, no contenido**: se implementa la franja con la pestaña
  `Home` poblada y las demás entran cuando tengan comandos detrás (una pestaña vacía es exactamente la
  mentira de affordance que S7 prohíbe). La franja queda lista para que agregar una pestaña sea un dato, no
  una cirugía.
- **L4 (defecto de línea base, descubierto al preparar el trabajo).** El árbol tenía
  `src/lib/ds/inventory.generated.ts` modificado y sin commitear: era la regeneración correcta
  (`pnpm ds:inventory`) que **sí** ve a los cinco `ToolLibrary*` ya commiteados, y por eso `catalog.test.ts`
  fallaba con `expected 20, received 25`. Con el archivo en HEAD las 5 suites de `src/lib/ds/` pasan
  (45 tests). Se revirtió ese archivo para dejar la línea base verde y se agrega **T0**: reconciliar
  catálogo e inventario. No es alcance nuevo del ribbon; es la deuda que el ribbon hubiera arrastrado
  igual, porque agregar cualquier componente mueve el mismo contador.
- **L5 (riesgo declarado antes de escribir código).** `Risk: item 3` — la altura del ribbon es geometría de
  cromo compartida: los floats del browser y el inspector, el HUD del viewport y el `viewport.top` del
  template consumen el mismo offset que esta ficha cambia, y el pedido nombró solo la barra superior. Por
  eso T6 incluye verificador independiente además de la revisión nativa.
- **L6 (frontera de los slices entregados).** `b8847f4` + `2b92ba6` + `dcdc79a` son el slice de diseño y
  documentación: 3 artboards (≈1 400 líneas de HTML autocontenido), el sync del sistema y la ficha. No es
  código de producción y no compite con el límite de ~400 líneas por unidad revisable. `25f924b` es T0
  solo. Desde T1 cada unidad es su propio commit de ≤400 líneas autoradas, tests y docs incluidos.
- **L7 (T1 y T2 se entregan como una sola unidad).** `catalog.test.ts` afirma que ningún componente queda
  con cero consumidores. Un átomo sin su molécula rompe esa aserción por una razón que no es un defecto,
  y arreglarla dos veces (T1 y otra vez en T2) sería churn de un test que dice la verdad. Los átomos
  `RibbonCommand`/`RibbonTab` y sus moléculas `RibbonGroup`/`RibbonTabs` se entregan juntos: al cerrar la
  unidad los dos átomos ya tienen consumidor real y la lista de ceros sólo nombra a las dos moléculas,
  con el comentario diciendo quién las consume en T3.
- **L8 (cierre: qué se entregó, qué encontró el verificador y qué contesta la revisión).** Commits del
  feature: `f885b63` (átomos + moléculas, T1+T2), `9a07f63` (organismo `RibbonToolbar` + una sola fuente de
  altura + colapso, T3+T4), `b38e911` (absorción de la tool rail, T5), `07ac39d` (slot muerto del template),
  `42700e1` (remediación del verificador), `11c577c` (`design/system.md`).
  **El verificador independiente (Risk: item 3) encontró cuatro defectos reales** que la suite propia no
  veía: los paneles reservaban `maxH: calc(100% - 114px)` con la geometría vieja (a 96 px se comían el status
  bar y no seguían el colapso); el ribbon colapsado perdía `Theme` y `Settings`, dejando sin salida el handler
  del tema; `Generate plan` había perdido el acento `cut` y con él la aserción de acción primaria; y la
  pestaña `Home` era un botón sin efecto. Los cuatro se arreglaron en `42700e1` y quedaron pineados en
  `RibbonToolbar.parity.test.ts` (paridad de comandos entre estados, acciones alcanzables colapsado, una sola
  acción primaria, y cada consumidor leyendo `--ribbon-h`).
  **Revisión nativa:** linaje `review-999113db4f1a1426`, tier `high` por escalación de item 3, lentes
  `review-risk`, `review-readability`, `review-reliability` — `approved` y ack consumido. Dos hallazgos
  **no bloqueantes**: `R2-001` (las dos ramas del ribbon duplican el set de comandos y pueden derivar; la
  paridad pinneada no cubre handler y razón de cada comando) y `R2-002` (la start screen declara `collapsed`
  y `data-ribbon` sin pasar nunca `ontogglecollapse`, así que parece cableado y no lo está).
  **Pendiente declarado:** ninguno sobre las referencias visuales — ver L9. `pnpm lint` queda con los 6 errores
  de formato preexistentes, ninguno de esta ficha (el commit `dcdc79a` incluso arregló el que tenía
  `INDEX.md`).
  La pestaña `Home` es la única poblada: `Board` y `View` entran, como datos, cuando tengan comandos.
- **L9 (corrección: las fixtures visuales no son de esta UI).** La L8 nació afirmando que
  `fixtures/ui/floating-shell.png` y su `manifest.json` «siguen describiendo la top bar de 48 px» y que la
  regeneración quedaba pendiente por falta de `sway`/`grim`. **Era falso**, y el error fue leer el texto
  `covers` del manifest sin mirar un solo pixel. Con `sway` y `grim` ya disponibles se pudo mirar el arnés:
  `scripts/ui-review-sway.sh:109` no levanta la app Svelte — corre `CAM_UI_SCENE=<escena> cargo run -p
  cam-desktop` y espera una ventana titulada `campilot` (`:117`). `cam-desktop/src/main.rs:34` es una
  ventana **eframe/egui** que monta `cam_ui::Shell`, con los tamaños de escena fijados en el binario
  (`FloatingShell => [1920, 1200]`, `:48-56`). Cero referencias a `svelte`, `vite`, `tauri dev` o `5173` en
  el script.
  **Prueba de que no colisionan con esta ficha:** `git diff --name-only cb05583..HEAD -- src-tauri/
  Cargo.toml Cargo.lock` devuelve **0 archivos**. Ningún crate Rust cambió, así que la captura del shell
  egui no puede haberse movido por este trabajo.
  **El hueco real, que sí queda anotado:** el shell **Svelte** —el que tiene el ribbon— nunca tuvo
  referencia visual. `just ui-review` es un stub («TODO: wire webview/Tauri visual review harness») y las
  tres escenas del manifest capturan el egui. Eso es deuda preexistente, no de esta ficha, y es el
  follow-up correcto si se quiere protección visual del workbench.
  **Estado del arnés en este entorno:** `sway` 1.12 y `grim` están instalados y el compositor headless
  arranca a la primera; la primera corrida falló por una razón distinta — `cargo run` seguía compilando
  cuando venció la espera de 30 s de la ventana (`floating-shell.app.log` termina en medio del build, en
  `Compiling cam-cli`). Un prebuild (`cargo build -p cam-desktop`) antes de correr el script resuelve eso.
- **L10 (dos deltas de diseño en el ribbon, T7).** Pedido del owner, verbatim: «perfect. pues ahora hay
  que implementar esos cambios». Comentarios del canvas: «vamos a moverlo a la ribbon para que tenga
  entidad propia» (`cpkafu68`) y «esto lo quitamos por que no sirve para nada» (`sux70mee`).
  **Delta A:** `Settings` deja de ser `IconButton` de la franja de pestañas y pasa a ser el único
  `RibbonCommand` con label del nuevo grupo `App`, último de la banda (File, Board, Job, App); colapsado,
  es el último comando mini tras un separador (File, Board, Job, sep, Settings). `Theme` queda intacto en
  los dos estados y `Settings` sigue siendo alcanzable y clickeable en ambos, con un solo control por
  estado. **Delta B:** se borra la píldora pasiva `Floating layout` con su recipe `layoutPill` y se quita
  el `gap` muerto de `bandRight`; el botón de colapso conserva geometría, posición y nombre accesible
  `Collapse ribbon`.
  **Evidencia observada:** RED con 5 tests fallando —`renders the band groups by their accessible labels`,
  `drops the layout pill and hosts settings in the App band group`, `keeps the Board commands in the
  collapsed mini row`, `orders the collapsed row as commands, Settings, search, Theme, expand` y `keeps
  Settings out of the tab strip in either state`— y GREEN con 39 tests pasando en las cuatro suites
  enfocadas. `pnpm check` en verde y `pnpm test` en verde (41 archivos, 342 tests). `pnpm lint` (biome 2.6.8)
  reporta **74 errores de formato**, todos preexistentes y ajenos a esta ficha: 73 markdown de
  `docs/**` y `odd/**` que este biome reflowea y `OperationInspector.test.ts`, ya commiteado; ninguno en
  los archivos que toca T7 (el pin nuevo se dejó con el formato del formateador). `catalog.ts` actualiza
  la descripción de `RibbonToolbar` para nombrar el grupo `App` en vez de «theme/settings actions».
- **L11 (cierre).** Pedido del owner, verbatim: «si no hay ningun hallazgo pendiente de resolver la
  podemos cerrar». No queda ningún hallazgo bloqueante: la revisión nativa sobre el linaje
  `review-999113db4f1a1426` terminó `approved` con su ack consumido, y los cuatro defectos del verificador
  quedaron arreglados en `42700e1` y pineados en `RibbonToolbar.parity.test.ts` (ver L8).
  **Los dos hallazgos no bloqueantes, con su disposición en el árbol actual:** `R2-001` —la banda
  (`RibbonToolbar.svelte:277-344`) y la fila mini (`:188-247`) del mismo organismo repiten hoy el mismo set
  de comandos (New, Open, Save, Save as, Open board sources, Layers, Origin, Generate plan, Tool library,
  Settings), así que pueden derivar— queda registrado como follow-up declarado no bloqueante. `R2-002` —la
  start screen declaraba `collapsed` y `data-ribbon` sin pasar nunca `ontogglecollapse`— ya no aplica:
  `data-ribbon` vive sólo en `src/routes/workbench/+page.svelte:203` y en las aserciones de
  `src/routes/workbench/page.test.ts:447,451,452,456` y `src/lib/components/organisms/RibbonToolbar.parity.test.ts:283,299,301`
  (más el selector de `src/app.css:41`), y `src/routes/+page.svelte` no lo menciona ni pasa
  `ontogglecollapse`. Esta ficha cierra sin escribir código: L10 dejó `pnpm lint` con errores de formato
  preexistentes y ajenos a la ficha, y este cierre no los toca.
