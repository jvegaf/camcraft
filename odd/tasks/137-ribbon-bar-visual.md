# 137 — Ribbon bar: legibilidad, solapamiento y set de iconos

La banda de comandos del workbench (`RibbonToolbar` + `RibbonCommand` + recetas) hoy superpone el
label sobre el glifo y se lee chica, y su set de iconos —SVG propios de 16 px en
`src/lib/components/atoms/icons.ts`— no está a la altura del resto del producto. Esta ficha fija la
geometría nueva, la elección del set de iconos y la verificación visual contra un artboard.

## Surfaces

- `src/lib/components/organisms/RibbonToolbar.svelte` y sus tests
- `src/lib/components/atoms/RibbonCommand.svelte`, `RibbonTab.svelte`, `Icon.svelte`, `icons.ts` y sus
  tests
- `src/app.css` (tokens de geometría del cromo)
- `design/ribbon-toolbar/`, `design/system.md`
- `odd/tasks/137-ribbon-bar-visual.md`, `odd/tasks/INDEX.md`

## Specs

- **S1** — El label de un comando nunca se superpone con su glifo, en ninguna de las dos
  presentaciones (`big` en la banda, `mini` en la fila colapsada). Origen: «se super ponen los labels
  de los iconos».
- **S2** — La banda se lee más grande. Origen: «se ve muy pequeña».
- **S3** — Se reemplaza el set de iconos del ribbon. Origen: «ademas deberiamos de cambiar los
  iconos, porque esos son muy feos».
- **S4** — Geometría decidida por el humano (dirección «máxima legibilidad»): banda **80 px**, total
  **112 px** (32 de tabstrip + 80), comando grande **72 × 62 px**, dos filas de **26 px** (glifo) y
  **14 px** (label) con **gap de 7 px**, label **12 px** con `line-height: 1`, glifo **24 px**.
  `--ribbon-h` pasa de `96px` a `112px`; `--ribbon-h-collapsed` queda en `34px`.
- **S5** — El set de iconos se elige viendo todas las direcciones antes de implementar. Origen:
  «necesitaria ver previamente todas las direcciones para poder elegir cual nos quedamos».
- **S6** — `IconName` es contrato compartido: el ribbon, el object browser, la tool library y los
  ajustes importan el mismo átomo `Icon`. Un cambio de set no puede romper esos consumidores; si una
  dirección renombra claves, el renombre se propaga en la misma unidad de trabajo.
- **S7** — La fila colapsada (`mini`, 34 px) conserva sus comandos y su `aria-label`; sólo cambia su
  glifo al set nuevo.

## Tasks

- **T1** — Tres direcciones de iconos en `design/ribbon-bar-icons/` con la geometría de S4, abiertas
  en el canvas. Route: writer. Commit: sí, junto con T2 cuando haya elección.
- **T2** — Elección humana de la dirección de iconos; se registra en `## Log` y en `design.json`.
- **T3** — Geometría en código: receta `ribbonCommand` (filas fijas, gap, label 12/1, glifo 24),
  `--ribbon-h: 112px` en `src/app.css`, alto de banda en `RibbonToolbar`, `Icon` con `lg = 24`.
  Tests de geometría/parity actualizados. Route: writer. Commit: sí.
- **T4** — Set de iconos elegido dentro de `icons.ts` (viewBox 24, claves `IconName` estables),
  cubriendo todos los nombres que hoy usa el ribbon. Tests de `Icon` actualizados. Route: writer.
  Commit: sí.
- **T3b** — Ancho del comando: `min-width` en vez de ancho fijo, para que un label largo no invada al
  comando vecino (hallazgo visual, ver L5). Route: writer. Commit: sí, junto con T3 o aparte.
- **T5** — Artboard de referencia actualizado a la geometría y los iconos finales
  (`design/ribbon-toolbar/`), y `design.json` con su `tradeoff` nuevo. Route: writer. Commit: sí.
- **T6** — Verificación visual: captura real a 1440×900 en
  `target/ui-review-diffs/ribbon-1440-v2.png`. Los tres estados del ribbon se leen sin solapamiento.

## Deudas declaradas

- El ribbon no se probó a 1024 px. Con `min-width` la banda crece y a 1440 sobra lugar, pero nadie
  midió la resolución angosta: es un límite conocido, no un problema resuelto.
- `scripts/ui-review-svelte.sh`, el gate visual canónico del repo, no corre en esta máquina porque
  falta `sway` y no hay Playwright ni navegadores en caché. La captura se hizo con Firefox headless,
  que el skill de revisión visual acepta como camino manual (L6).
- El artboard `design/ribbon-toolbar/02-tabbed-ribbon.html` duplica el inventario de comandos entre
  la banda expandida y la demo colapsada (hallazgo `R2-001` del review de T5). Un cambio futuro de
  comandos hay que hacerlo en los dos lugares o los dos estados se separan.
- `design/system.md` quedó sincronizado, pero el ribbon de 112 px no está descrito ahí: el system
  documenta tokens, no geometría de cromo. Si el 112 px se vuelve canon, merece una línea.

## Log

- **L1** — «tenemos que arreglar el aspecto visual de la ribbon bar, porque ahora entre que se super
  ponen los labels de los iconos junto con que se ve muy pequena.... ademas deberiamos de cambiar los
  iconos, porque esos son muy feos»
- **L2** — Decisión de tamaño: dirección C («Banda 80 px · label 12 px · glifo 24 px»), con el costo
  asumido de 16 px menos de canvas y ~4 comandos menos por grupo a 1440 px. Ver S4.
- **L3** — Decisión de iconos: no se elige todavía; «necesitaria ver previamente todas las direcciones
  para poder elegir cual nos quedamos». Ver S5, T1 y T2. Queda pendiente para después de T2 la
  decisión de entrega (paths vendorizados en `icons.ts`, sin dependencia nueva, frente a instalar
  `lucide-svelte` como dependencia de producción).
- **L4** — Evidencia de exploración: `design/ribbon-toolbar/02-tabbed-ribbon.html:69-75` define la
  banda en 64 px y el comando grande en 58 × 48 con filas de 20 px + 11 px, gap 5 px y
  `font-size:10px` en el label; `src/app.css:37` fija `--ribbon-h: 96px`. No hay librería de iconos
  instalada (`package.json`, `node_modules`). `design/system.md` está más viejo que `src/app.css` y
  `styled-system/types/tokens.d.ts`: no se sincronizó y sus tokens se consideran desactualizados.
- **L5** — Verificación visual (T6, primera pasada): captura real a 1440×900 en
  `target/ui-review-diffs/ribbon-1440.png` y recorte de la banda en `ribbon-crop.png`. El apilado
  vertical quedó resuelto —el label ya no pisa el glifo—, pero aparece un defecto que ningún test
  podía ver: con `w: 72px` fijo y `white-space: nowrap`, los labels largos desbordan el box y se
  montan sobre el comando vecino. «Open board sources» se superpone con Layers y «Generate plan» con
  «Export G-code». Apertura de **S1**: el label de un comando tampoco puede tocar el de otro. Se
  corrige en T3b con `min-width` y padding horizontal, sin truncar ni acortar labels.
- **L6** — Incidente de entorno, no del repo: `scripts/ui-review-svelte.sh` no puede correr porque
  `sway` no está instalado y no hay Playwright ni navegadores en caché. La captura se hizo con
  `firefox --headless --window-size=1440,900`, que es el camino «manual» del skill de revisión
  visual; no se instaló nada.
