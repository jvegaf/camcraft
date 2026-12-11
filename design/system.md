---
page-id: 30
---
# Camcraft design system (workbench v2)

Sistema visual para Camcraft con lenguaje de familia SolidCraft. Adapta patrones de SolidCraft (jerarquía de bordes, superficies flotantes/compactas, command search, densidad sobria) al dominio CAM de PCB de Camcraft.

**Estado del sync:** regenerado desde las fuentes actuales del proyecto. Los valores de abajo son los declarados en las fuentes leídas; ningún valor fue inventado. Todo artboard usa estos tokens por nombre de rol, nunca por literal inventado.

## Fuentes

| Fuente | Qué aporta |
| --- | --- |
| `src/app.css` | **Puente CSS.** Declara las custom properties de `:root` (`--bg-*`, `--line-*`, `--text-*`, `--sel*`, `--cut*`, `--ok/warn/danger`, `--radius-*`, `--shadow-float`, `--font/--mono`, `--ribbon-h*`) y la regla `[data-ribbon='collapsed']`; fija `html, body` a `--bg-canvas`. |
| `src/lib/ds/camcraft.preset.ts` | **Autoridad de tokens Panda.** Colores semánticos (dark `base` + `_light`), fuentes, radios, `shadows.float`, `textStyles`, y las recipes `button`/`panel`/`input`/`badge`. |
| `src/lib/ds/primitives.ts` | Recipes de primitivos: `icon`, `iconButton`, `atomButton`, `statusDot`, `keyHint`, `panelSection`, `panelRow`, `commandSearch`, `ribbonCommand`, `ribbonTab`, `ribbonGroup` (variantes, tamaños, motion de transición). |
| `src/lib/ds/templates.ts` | Slot recipe `workbenchTemplate` — frame/layout; los slots `topBar` y `statusBar` son `display: contents` (la altura de barra no la impone el template). |
| `src/lib/ds/theme.ts` | Mecanismo de tema: `applyTheme` escribe/elimina `data-theme` en `:root`; `readTheme`/`toggleTheme`; preferencia `dark`/`light`/`system` (default efectivo `dark` sin atributo). |
| `panda.config.ts` | Compone `preset-base` + `preset-panda` + `camcraftPreset`; declara las conditions `_light`/`_dark`/`light`/`dark` sobre `[data-theme=light|dark]`. |
| `styled-system/types/tokens.d.ts` | Tokens registrados (generado por Panda): confirma nombres de `ColorToken`, `RadiusToken`, `ShadowToken`, `FontToken`, etc. No es autoridad de valores. |
| `styled-system/recipes/*.js` | Config de variantes/tamaños/slots generada por Panda (autoridad de valores de variante). |
| `src/lib/components/` | Reglas reales de componente (props, aria, disabled, composición). |
| `design/system.html` | Tablero del sistema: renderiza estos tokens y los componentes núcleo. |
| `design/camcraft-workbench-v2/*.html`, `design/ribbon-toolbar/*.html` | Artboards que ejercitan el sistema. |

Histórico (no consumido por el shell Svelte/Tauri actual): `crates/cam-ui/src/theme.rs` era la fuente de roles/paleta cuando el shell era Rust. Si algo diverge, gana `camcraft.preset.ts`.

## Principios

1. **Canvas primero.** El viewport es la superficie más oscura/profunda; los paneles suben en la escalera de luminancia. Nada compite con la geometría.
2. **Dos señales.** `Sel` (cian) = selección/foco/estado activo. `Cut` (ámbar) = acción de corte/material/toolpath/acción primaria de fabricación. El resto es neutro o veredicto.
3. **Jerarquía de bordes, no cajas anidadas.** Los bordes comunican estructura; no se usan para decorar cada campo.
4. **Familia SolidCraft, dominio Camcraft.** Se toman patrones de shell (floating/compact, browser/inspector/command search/status), no el modelo CAD paramétrico de SolidCraft.
5. **Cromo honesto.** Un control sin comando detrás se dibuja `disabled` y dice su razón en texto (patrón de `ToolRail.svelte`), nunca un click que no hace nada ni un `⌘K` que no existe.

## Jerarquía de bordes (SolidCraft family)

| Nivel | Rol | Uso en Camcraft | Token / var |
| --- | --- | --- | --- |
| **Primary** | Borde exterior | Cards flotantes, paneles docked, menús/popovers, dialogs, start screen | `border` (`#35404c` dark / `#c3ccd6` light) vía `--line-strong` |
| **Secondary** | División mayor | Header/footer de panel, separación ribbon/contenido, split entre zonas principales | `hairline` (`#262d36` dark / `#dde3ea` light) reforzado en contexto de sección, vía `--line-hair` |
| **Tertiary** | Separador interno | Grupos dentro de una sección, filas, divisores suaves | `hairline` simple o al 70% según superficie (`--line-hair`) |

No agregar bordes nuevos si `hairline`/`border` resuelven el caso. Fuente: `src/lib/ds/camcraft.preset.ts` (colores `border`/`hairline`), `src/app.css` (`--line-strong`/`--line-hair`), `design/system.md` previo.

## Color

Los colores de rol se declaran como semantic tokens en `src/lib/ds/camcraft.preset.ts` (`base` = dark default, `_light` = `[data-theme=light]`) y se exponen como CSS custom properties en `src/app.css` (`:root`). El tema se aplica por `data-theme` en `:root` (`src/lib/ds/theme.ts`); sin atributo, el default es el dark.

### CSS custom properties (color)

Cada fila es una custom property declarada en `src/app.css`.

| Token (CSS var) | Valor declarado | Uso | Fuente |
| --- | --- | --- | --- |
| `--bg-app` | `token(colors.app)` | Fondo de app detrás de paneles | `src/app.css` |
| `--bg-canvas` | `token(colors.canvas)` | Viewport/dibujo, superficie más profunda; también `html, body` bg | `src/app.css` |
| `--bg-panel` | `token(colors.panel)` | Paneles, app bar, status bar, cards docked | `src/app.css` |
| `--bg-raised` | `token(colors.raised)` | Controles, hover, filas elevadas | `src/app.css` |
| `--bg-overlay` | `token(colors.overlay)` | Popovers, menús, dialogs, cards flotantes | `src/app.css` |
| `--line-hair` | `token(colors.hairline)` | Separador terciario/secundario sutil | `src/app.css` |
| `--line-strong` | `token(colors.border)` | Borde primario de controles/cards | `src/app.css` |
| `--text-hi` | `token(colors.textHi)` | Títulos, valores activos, nombres | `src/app.css` |
| `--text` | `token(colors.text)` | Texto normal, labels, filas | `src/app.css` |
| `--text-dim` | `token(colors.textDim)` | Metadata, ayudas, unidades | `src/app.css` |
| `--text-off` | `token(colors.textOff)` | Disabled/placeholder; nunca cuerpo | `src/app.css` |
| `--sel` | `token(colors.sel)` | Selección, foco, activo | `src/app.css` |
| `--sel-soft` | `token(colors.selSoft)` | Wash de selección | `src/app.css` |
| `--cut` | `token(colors.cut)` | Toolpath/corte/acción primaria CAM | `src/app.css` |
| `--cut-soft` | `token(colors.cutSoft)` | Wash de corte/primario | `src/app.css` |
| `--ok` | `token(colors.ok)` | Válido, listo | `src/app.css` |
| `--warn` | `token(colors.warn)` | Advertencia | `src/app.css` |
| `--danger` | `token(colors.danger)` | Error/refusal | `src/app.css` |

### Dark (default, `base`)

Valores resueltos del preset para `data-theme` ausente o `dark`.

| Rol (`colors.*`) | Valor | Uso | Fuente |
| --- | --- | --- | --- |
| `app` | `#12151a` | Fondo de app detrás de paneles | `src/lib/ds/camcraft.preset.ts` |
| `canvas` | `#0d1014` | Viewport/dibujo, superficie más profunda | `src/lib/ds/camcraft.preset.ts` |
| `panel` | `#171b21` | Paneles, app bar, status bar, cards docked | `src/lib/ds/camcraft.preset.ts` |
| `raised` | `#1e242b` | Controles, hover, filas elevadas | `src/lib/ds/camcraft.preset.ts` |
| `overlay` | `#232a32` | Popovers, menús, dialogs, cards flotantes | `src/lib/ds/camcraft.preset.ts` |
| `hairline` | `#262d36` | Separador terciario/secundario sutil | `src/lib/ds/camcraft.preset.ts` |
| `border` | `#35404c` | Borde primario de controles/cards | `src/lib/ds/camcraft.preset.ts` |
| `textHi` | `#e7ecf3` | Títulos, valores activos, nombres | `src/lib/ds/camcraft.preset.ts` |
| `text` | `#c3ccd8` | Texto normal, labels, filas | `src/lib/ds/camcraft.preset.ts` |
| `textDim` | `#8b95a3` | Metadata, ayudas, unidades | `src/lib/ds/camcraft.preset.ts` |
| `textOff` | `#5c6673` | Disabled/placeholder; nunca cuerpo | `src/lib/ds/camcraft.preset.ts` |
| `sel` | `#6fd3e8` | Selección, foco, activo | `src/lib/ds/camcraft.preset.ts` |
| `selSoft` | `rgba(111,211,232,.13)` | Wash de selección | `src/lib/ds/camcraft.preset.ts` |
| `cut` | `#f5a623` | Toolpath/corte/acción primaria CAM | `src/lib/ds/camcraft.preset.ts` |
| `cutSoft` | `rgba(245,166,35,.13)` | Wash de corte/primario | `src/lib/ds/camcraft.preset.ts` |
| `ok` | `#5ec27f` | Válido, listo | `src/lib/ds/camcraft.preset.ts` |
| `warn` | `#f0b429` | Advertencia | `src/lib/ds/camcraft.preset.ts` |
| `danger` | `#f2635f` | Error/refusal | `src/lib/ds/camcraft.preset.ts` |

### Light (`_light`, `[data-theme=light]`)

Valores resueltos del preset cuando `data-theme="light"` está activo en `:root` (`src/lib/ds/theme.ts`, condition `_light` en `panda.config.ts`).

| Rol (`colors.*`) | Valor | Uso | Fuente |
| --- | --- | --- | --- |
| `app` | `#eef1f5` | Fondo de app detrás de paneles | `src/lib/ds/camcraft.preset.ts` |
| `canvas` | `#f7f9fb` | Viewport/dibujo, superficie más profunda | `src/lib/ds/camcraft.preset.ts` |
| `panel` | `#ffffff` | Paneles, app bar, status bar, cards docked | `src/lib/ds/camcraft.preset.ts` |
| `raised` | `#f2f5f8` | Controles, hover, filas elevadas | `src/lib/ds/camcraft.preset.ts` |
| `overlay` | `#ffffff` | Popovers, menús, dialogs, cards flotantes | `src/lib/ds/camcraft.preset.ts` |
| `hairline` | `#dde3ea` | Separador terciario/secundario sutil | `src/lib/ds/camcraft.preset.ts` |
| `border` | `#c3ccd6` | Borde primario de controles/cards | `src/lib/ds/camcraft.preset.ts` |
| `textHi` | `#12181f` | Títulos, valores activos, nombres | `src/lib/ds/camcraft.preset.ts` |
| `text` | `#2b3440` | Texto normal, labels, filas | `src/lib/ds/camcraft.preset.ts` |
| `textDim` | `#5f6b7a` | Metadata, ayudas, unidades | `src/lib/ds/camcraft.preset.ts` |
| `textOff` | `#8b95a3` | Disabled/placeholder; nunca cuerpo | `src/lib/ds/camcraft.preset.ts` |
| `sel` | `#0d7c92` | Selección, foco, activo | `src/lib/ds/camcraft.preset.ts` |
| `selSoft` | `rgba(13,124,146,.09)` | Wash de selección | `src/lib/ds/camcraft.preset.ts` |
| `cut` | `#8b5100` | Toolpath/corte/acción primaria CAM | `src/lib/ds/camcraft.preset.ts` |
| `cutSoft` | `rgba(139,81,0,.08)` | Wash de corte/primario | `src/lib/ds/camcraft.preset.ts` |
| `ok` | `#1f7a43` | Válido, listo | `src/lib/ds/camcraft.preset.ts` |
| `warn` | `#96610a` | Advertencia | `src/lib/ds/camcraft.preset.ts` |
| `danger` | `#b3342f` | Error/refusal | `src/lib/ds/camcraft.preset.ts` |

Los colores de material/stock (`StockTop/Bottom/Edge`) se mantienen para la vista 3D; no se usan como acentos de UI (nota heredada del sistema anterior). Los dots `copper` (`#c47a2c`) y `drill` (`#7cc7ff`) que dibuja el artboard **no tienen token** y viven solo en el artboard (comentado en `src/lib/ds/primitives.ts`, recipe `statusDot`).

## Tipografía

Las familias se declaran como tokens de fuente en `src/lib/ds/camcraft.preset.ts` y se exponen como CSS custom properties en `src/app.css`.

| Token (CSS var) | Valor declarado | Uso | Fuente |
| --- | --- | --- | --- |
| `--font` | `token(fonts.sans)` | Fuente base de UI (`body`, `label`, etc.) | `src/app.css` |
| `--mono` | `token(fonts.mono)` | Coordenadas, IDs, valores tabulares | `src/app.css` |

| Token Panda | Valor | Uso | Fuente |
| --- | --- | --- | --- |
| `fonts.sans` | `Inter, "Inter UI", ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif` | Familia sans de UI | `src/lib/ds/camcraft.preset.ts` |
| `fonts.mono` | `ui-monospace, SFMono-Regular, Menlo, monospace` | Familia mono | `src/lib/ds/camcraft.preset.ts` |

### Text styles (`textStyles.*`)

Registrados en `src/lib/ds/camcraft.preset.ts` y consumidos como `textStyle: '<name>'`.

| Token | Valor | Uso | Fuente |
| --- | --- | --- | --- |
| `hero` | `28px / 600 / 1.15` | Pantallas vacías/start, con mucha restricción | `src/lib/ds/camcraft.preset.ts` |
| `dialog` | `20px / 600 / 1.3` | Título de modal/dialog | `src/lib/ds/camcraft.preset.ts` |
| `title` | `15px / 600 / 1.4` | Nombre de documento, sección fuerte | `src/lib/ds/camcraft.preset.ts` |
| `body` | `13px / 400 / 1.4` | Texto base | `src/lib/ds/camcraft.preset.ts` |
| `label` | `12px / 500 / 1.4` | Botones, tabs, labels de control | `src/lib/ds/camcraft.preset.ts` |
| `small` | `12px / 400 / 1.4` | Metadata, filas secundarias | `src/lib/ds/camcraft.preset.ts` |
| `caption` | `11px / 500 / 1.4 / 0.06em / uppercase` | Encabezados de sección, chips, grupos | `src/lib/ds/camcraft.preset.ts` |
| `mono` | `12px / 400 / 1.4 / mono` | Coords, Z, unidades, IDs | `src/lib/ds/camcraft.preset.ts` |

`caption` ya trae mayúsculas y tracking, así que no hay que repetirlos a mano.

## Espaciado

No hay tokens de espaciado declarados por el proyecto en `src/lib/ds/camcraft.preset.ts` ni custom properties de spacing en `src/app.css`. El proyecto compone `preset-panda` en `panda.config.ts`, cuyos tokens de spacing numéricos (escala Panda) están registrados en `styled-system/types/tokens.d.ts`; el sistema no declara una escala propia. Los valores de abajo son literales de spacing usados en recipes/templates (no tokens del proyecto).

| Valor | Uso observado | Fuente |
| --- | --- | --- |
| `2px` | gap mínimo (ribbon group row), `py` de badge | `src/lib/ds/primitives.ts`, `src/lib/ds/camcraft.preset.ts` |
| `4px` | padding fino de head de sección (`px: '4px'`), gutter superior de viewport (`top: calc(var(--ribbon-h) + 4px)`) | `src/lib/ds/primitives.ts`, `src/lib/ds/templates.ts` |
| `5px` | padding horizontal de keyHint (`px: '5px'`) | `src/lib/ds/primitives.ts` |
| `6px` | gap de atomButton, margen inferior de head de sección | `src/lib/ds/primitives.ts` |
| `8px` | gap estándar (button, panelSection head, panelRow, commandSearch) y padding horizontal de row/badge | `src/lib/ds/camcraft.preset.ts`, `src/lib/ds/primitives.ts` |
| `10px` | padding horizontal de control/input/ribbon group/atomButton sm | `src/lib/ds/camcraft.preset.ts`, `src/lib/ds/primitives.ts` |
| `12px` | padding md (button/atomButton/ribbonTab), margen inferior de sección | `src/lib/ds/camcraft.preset.ts`, `src/lib/ds/primitives.ts` |

## Radios

| Token (CSS var) | Valor declarado | Uso | Fuente |
| --- | --- | --- | --- |
| `--radius-control` | `token(radii.control)` | Botones, inputs, chips pequeños | `src/app.css` |
| `--radius-panel` | `token(radii.panel)` | Cards docked, paneles, filas agrupadas | `src/app.css` |
| `--radius-overlay` | `token(radii.overlay)` | Cards flotantes / popovers grandes | `src/app.css` |
| `--radius-dialog` | `token(radii.dialog)` | Modals/dialogs (y radio mayor de contenedor) | `src/app.css` |

| Token Panda | Valor | Uso | Fuente |
| --- | --- | --- | --- |
| `radii.control` | `4px` | Controles | `src/lib/ds/camcraft.preset.ts` |
| `radii.panel` | `6px` | Paneles/cards docked | `src/lib/ds/camcraft.preset.ts` |
| `radii.overlay` | `8px` | Overlays/popovers | `src/lib/ds/camcraft.preset.ts` |
| `radii.dialog` | `10px` | Dialogs / contenedor mayor | `src/lib/ds/camcraft.preset.ts` |

## Alturas y layout (custom properties)

| Token (CSS var) | Valor declarado | Uso | Fuente |
| --- | --- | --- | --- |
| `--ribbon-h` | `96px` | Alto de ribbon expandido (fuente única leída por layout) | `src/app.css` |
| `--ribbon-h-collapsed` | `34px` | Alto de ribbon colapsado | `src/app.css` |

`[data-ribbon='collapsed']` reasigna `--ribbon-h: var(--ribbon-h-collapsed)` (fuente: `src/app.css`). El template `workbenchTemplate` posiciona el viewport con `top: calc(var(--ribbon-h) + 4px)` y gutters laterales/inferiores `34px` (`src/lib/ds/templates.ts`). `statusBar` y `topBar` son slots `display: contents` en el template (no imponen altura propia).

## Sombras

| Token (CSS var) | Valor declarado | Uso | Fuente |
| --- | --- | --- | --- |
| `--shadow-float` | `0 1px 0 rgba(255,255,255,.03), 0 12px 32px rgba(0,0,0,.42)` | Sombra de superficies flotantes (literal declarado en `:root`) | `src/app.css` |

| Token Panda | Valor | Uso | Fuente |
| --- | --- | --- | --- |
| `shadows.float` | `0 1px 0 rgba(255,255,255,.03), 0 12px 32px rgba(0,0,0,.42)` | Única sombra del sistema: superficies flotantes (cards docked/floating, HUD). Consumida por la recipe `panel` (`boxShadow: 'float'`) | `src/lib/ds/camcraft.preset.ts` |

Sombra solo en superficie flotante. Una barra docked o el status bar no llevan sombra; se separan con `hairline`. Nota: `--shadow-float` (app.css) y `shadows.float` (preset) declaran el mismo valor; el preset es la autoridad de token y la recipe `panel` consume el token. El frame de `workbenchTemplate` usa una sombra de shell separada, literal en template: `0 24px 80px rgba(0,0,0,.45)` (`src/lib/ds/templates.ts`).

## Motion

No hay tokens de motion declarados por el proyecto en `src/lib/ds/camcraft.preset.ts` (sin `durations`/`easings` propios). Los tokens `durations.*`/`easings.*` registrados en `styled-system/types/tokens.d.ts` provienen de `preset-panda`, no del proyecto.

| Propiedad | Valor declarado | Uso | Fuente |
| --- | --- | --- | --- |
| Duración | `120ms` | Hover, color, borde, fondo (transiciones de interacción) | `src/lib/ds/camcraft.preset.ts` (`button`: `transition: all 120ms ease`); `src/lib/ds/primitives.ts` (`iconButton`, `atomButton`, `ribbonCommand`, `ribbonTab`) |
| Easing | `ease` | Misma transición de interacción | `src/lib/ds/camcraft.preset.ts`, `src/lib/ds/primitives.ts` |
| Stagger | *(ninguno declarado en fuentes)* | — | — |
| `prefers-reduced-motion` | *(ninguna regla declarada en `src/app.css`, preset, primitives, templates ni `panda.config.ts`)* | El comportamiento de reducción de motion no está declarado en las fuentes de diseño; los artboards deben respetar `prefers-reduced-motion: reduce` por la regla de accesibilidad del skill. | Búsqueda en fuentes de diseño (sin coincidencias) |

No hay valores de stagger. Cualquier estado nuevo usa `120ms ease` y nada más lento para hover (convención observada en las recipes existentes).

## Componentes (patrones SolidCraft family)

Definidos por recipes en `src/lib/ds/camcraft.preset.ts` y `src/lib/ds/primitives.ts` (fuente de verdad). Las configs generadas en `styled-system/recipes/*.js` confirman variantes/tamaños/slots.

### Foco y disabled (tratamiento común)

- **Focus visible:** `outline: 2px solid` con `outlineColor: sel`, `outlineOffset: -1px` (`focusRing` en `src/lib/ds/primitives.ts`; también en recipe `input` del preset). Se aplica en `iconButton`, `atomButton`, `ribbonCommand`, `ribbonTab`, `panelRow`, `input` y en el toggle interno de `PanelSection` (`_focusVisible` en componente).
- **Disabled (base):** `opacity: 0.5` + `cursor: not-allowed` en `button` (preset), `atomButton`, `iconButton`, `input`. Nunca solo color.
- **Disabled (ribbonCommand):** `color: textOff`, `cursor: not-allowed`, label (`span`) `textOff`, hover neutralizado. Con `tone: cut` disabled mantiene acento atenuado: `color: cut`, `opacity: 0.5`, `background: cutSoft`, label `cut`, hover mantiene `cutSoft` (`src/lib/ds/primitives.ts`).
- **Disabled (commandSearch field):** campo `disabled` con `color: textOff`, `cursor: not-allowed`; se muestra razón en texto y se enlaza con `aria-describedby` (componente `CommandSearch.svelte`).

### App bar / command bar (ribbon)

- Fondo `panel`, borde inferior `hairline` (estructura de `workbenchTemplate` / componentes).
- Franja de pestañas (32px en artboard) y banda de comandos (64px): grupos rotulados (`ribbonGroup`) y comandos (`ribbonCommand` tamaño `big` 58×48 / `mini` 28×24).
- El comando primario CAM (`Generate plan`) usa tono `cut` (`ribbonCommand` variant `tone: cut`, `atomButton` variant `primary` = cut accent). Los que no tienen comando detrás van `disabled` con la razón en el DOM.
- Colapsado: controlado por `--ribbon-h` / `--ribbon-h-collapsed` y `[data-ribbon='collapsed']` (`src/app.css`); el colapso no se persiste (ver `theme.ts` solo persiste tema, no ribbon).
- Command search (`commandSearch`): `role="search"`, sin `onquery` queda `disabled` con razón en texto (`aria-describedby`); no promete atajo inexistente.

### Botones y controles

| Recipe / componente | Variantes | Tamaños / notas | Fuente |
| --- | --- | --- | --- |
| `Button.svelte` (usa `atomButton`) | `variant: primary \| secondary \| ghost` | `sm` h28/px10/12px, `md` h30/px12/13px; `type` button/submit/reset; expone `data-variant`/`data-size` | `src/lib/components/atoms/Button.svelte`, `src/lib/ds/primitives.ts` (`atomButton`), `styled-system/recipes/atom-button.js` |
| `IconButton.svelte` (usa `iconButton`) | — | `sm` 24×24, `md` 30×30; `ariaLabel` requerido; icono por nombre | `src/lib/components/atoms/IconButton.svelte`, `src/lib/ds/primitives.ts`, `styled-system/recipes/icon-button.js` |
| `Icon.svelte` (usa `icon`) | — | `sm` 14, `md` 16, `lg` 20 (stroke 1.6, `currentColor`); decorativo sin `label` (`aria-hidden`), `role="img"` con label | `src/lib/components/atoms/Icon.svelte`, `src/lib/components/atoms/icons.ts`, `src/lib/ds/primitives.ts` |
| `button` (recipe preset) | `variant: ghost \| secondary \| solid \| primary \| danger` | `sm` h28, `md` h32, `icon` 32×32; `primary` preset = acento Sel (`border/sel`, `bg/selSoft`) | `src/lib/ds/camcraft.preset.ts`, `styled-system/recipes/button.js` |
| `RibbonCommand.svelte` (usa `ribbonCommand`) | `tone: default \| cut`, `size: big \| mini` | `big` 58×48 (icono 20 + label 10), `mini` 28×24 (solo icono 14); `aria-label` siempre = comando; razón en `title` + texto visualmente oculto | `src/lib/components/atoms/RibbonCommand.svelte`, `src/lib/ds/primitives.ts`, `styled-system/recipes/ribbon-command.js` |
| `RibbonTab.svelte` / `RibbonTabs.svelte` (usa `ribbonTab`) | `selected: true \| false` | h32, px12, indicador inferior 2px `sel` cuando selected; `role="tab"`/`aria-selected`, tablist con `aria-label` | `src/lib/components/atoms/RibbonTab.svelte`, `src/lib/components/molecules/RibbonTabs.svelte`, `src/lib/ds/primitives.ts` |
| `StatusDot.svelte` (usa `statusDot`) | `tone: neutral \| ok \| selected \| draft \| cut \| warn \| danger` | 8px circular; decorativo sin `label`, `role="img"` con label; expone `data-tone` | `src/lib/components/atoms/StatusDot.svelte`, `src/lib/components/atoms/tone.ts`, `src/lib/ds/primitives.ts` |
| `KeyHint.svelte` (usa `keyHint`) | — | chip mono (`kbd`), px5/py1, radius control | `src/lib/components/atoms/KeyHint.svelte`, `src/lib/ds/primitives.ts` |
| `Select.svelte` (usa `input` recipe) | — | `<select>` nativo estilado oscuro: h30, pl9 pr28, bg `panel`, texto 12px; chevron inline SVG; conserva semántica/foco nativo | `src/lib/components/atoms/Select.svelte`, `src/lib/ds/camcraft.preset.ts` (`input`) |
| `badge` (recipe preset) | — | 11px, pill (`radius 999px`), `px8 py2` | `src/lib/ds/camcraft.preset.ts`, `styled-system/recipes/badge.js` |
| `input` (recipe preset) | — | px10/py8, radius control, bg `app`, focus ring sel | `src/lib/ds/camcraft.preset.ts`, `styled-system/recipes/input.js` |

### Superficies / layout

- `panel` recipe: fondo `panel`, borde `border`, radio `panel`, sombra `float`; variante `overlay` (`overlay` bg + `overlay` radius). Fuente: `src/lib/ds/camcraft.preset.ts`, `styled-system/recipes/panel.js`.
- `workbenchTemplate`: frame con `border` primary, `radius: dialog`, sombra de frame `0 24px 80px rgba(0,0,0,.45)` (literal de template), backdrop de canvas con grid/radial basado en tokens. Slots: `root/backdrop/topBar/viewport/viewportHud/browser/inspector/statusBar`. Fuente: `src/lib/ds/templates.ts`, `styled-system/recipes/workbench-template.js`.
- `PanelSection.svelte` / recipe `panelSection`: slots `root/head/title/rule/count/body`; header con caption + rule + count opcional; disclosure opcional (`collapsible`/`collapsed`, botón con `aria-expanded` y label expand/collapse). Fuente: `src/lib/components/molecules/PanelSection.svelte`, `src/lib/ds/primitives.ts`.
- `PanelRow.svelte` / recipe `panelRow`: slots `root/label/meta`; variantes `interactive` y `selected` (compound: selected+interactive mantiene `selSoft` en hover); renderiza `<button>` si hay `onclick`, si no `<div>`; marca selección con `aria-current="true"`. Fuente: `src/lib/components/molecules/PanelRow.svelte`, `src/lib/ds/primitives.ts`.
- `CommandSearch.svelte` / recipe `commandSearch`: slots `root/field/reason`; `role="search"`; sin `onquery` el input queda `disabled`, muestra razón (`aria-describedby`) y oculta el atajo. Fuente: `src/lib/components/molecules/CommandSearch.svelte`, `src/lib/ds/primitives.ts`.
- `RibbonGroup.svelte` / recipe `ribbonGroup`: slots `root/row/caption`; `role="group"` con `aria-label`. Fuente: `src/lib/components/molecules/RibbonGroup.svelte`, `src/lib/ds/primitives.ts`.

### Browser / inspector / status / start

- Browser/árbol: filas clickeables (`panelRow` interactive), selección con `selSoft` + texto `textHi` + `aria-current`.
- Inspector contextual: edita el objeto seleccionado; campos con label `textDim`, input sobre `app/raised` + borde `border`.
- Status bar: coords/estado inmediato (mono), contexto a la derecha; chips discretos.
- Start screen: misma familia visual; dos acciones claras (nuevo/abrir); recientes con nombre/path/tiempo.

## Mecanismo de tema

Implementación exacta en `src/lib/ds/theme.ts`:
- `applyTheme(theme, root=document.documentElement)`: si `theme` es `'light'` o `'dark'`, escribe `root.dataset.theme = theme`; cualquier otro valor (`'system'` incluido) elimina el atributo para caer al dark default.
- `readTheme(root)`: devuelve `'light'` si `root.dataset.theme === 'light'`, si no `'dark'` (default dark sin atributo).
- `toggleTheme(root)`: lee el tema actual, calcula el opuesto (`light`↔`dark`), aplica y devuelve el nuevo.
- `saveThemePreference(theme)`: serializa escrituras (`writeChain`), invoca `update_settings`, aplica el tema confirmado por backend (`saved.theme`) solo si es la última escritura solicitada; en error restaura la preferencia persistida (`restorePersistedTheme`) y re-lanza.
- `restorePersistedTheme()`: intenta `get_settings` como autoridad y aplica; si falla, aplica el último valor confirmado localmente (`persistedTheme`).
- `loadThemePreference()`: lee `get_settings`, actualiza `persistedTheme`, aplica y devuelve el tema.

La preferencia de tema se persiste; el colapso del ribbon no se persiste.

## Accesibilidad y comportamiento

- Contraste AA mínimo en texto/controles (objetivo del sistema; ver tablero `design/system.html`).
- `:focus-visible` con `sel`, offset −1px (declarado en recipes: `input`, `iconButton`, `atomButton`, `ribbonCommand`, `ribbonTab`, `panelRow`, etc.).
- `prefers-reduced-motion`: no hay regla declarada en las fuentes de diseño (`src/app.css`/preset/primitives/templates/panda config); los artboards la respetan y ninguna información debe depender de animación.
- Estados vacíos, sin resultado, error, carga y deshabilitado explícitos, cada uno con su texto.
- No depender de hover para acciones esenciales: un tooltip no es la única fuente de un label.
- El mecanismo de tema aplica `data-theme` solo con valores `light`/`dark`; `system`/ausente remueve el atributo y cae al dark default.
