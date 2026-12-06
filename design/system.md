---
page-id: 30
---
# Camcraft design system (workbench v2)

Sistema visual para Camcraft con lenguaje de familia SolidCraft. Adapta patrones de SolidCraft (jerarquía de bordes, superficies flotantes/compactas, command search, densidad sobria) al dominio CAM de PCB de Camcraft.

**Estado del sync:** resincronizado contra el preset de Panda. Los valores de abajo son los que `camcraftPreset` registra hoy; todo artboard los usa por nombre de rol, nunca por literal inventado.

## Fuentes

| Fuente | Qué aporta |
| --- | --- |
| `src/lib/ds/camcraft.preset.ts` | **Autoridad de tokens.** Colores semánticos (dark + `_light`), radios, `shadows.float`, `textStyles`, condiciones y las recipes `button`/`panel`/`input`/`badge`. |
| `src/lib/ds/primitives.ts` | Recipes de primitivos: `icon`, `iconButton`, `atomButton`, `statusDot`, `keyHint`, `panelSection`, `panelRow`, `commandSearch` (con sus variantes y tamaños). |
| `src/lib/ds/templates.ts` | Slot recipe `workbenchTemplate` — los slots `topBar` y `statusBar` son `display: contents`, así que la altura de la barra no la impone el template. |
| `src/app.css` | Puente de las *legacy CSS vars* a tokens Panda (`--bg-panel: token(colors.panel)`, etc.) y el orden de `@layer`. |
| `panda.config.ts` | Compone `preset-base` + `preset-panda` + `camcraftPreset`; declara las conditions `_light`/`_dark`/`light`/`dark` sobre `[data-theme=…]`. |
| `styled-system/types/tokens.d.ts` | Tokens registrados (generado): `ColorToken`, `RadiusToken`, `ShadowToken`, etc. Sirve para verificar que un nombre existe antes de usarlo. |
| `design/system.html` | Tablero del sistema: renderiza estos tokens y los componentes núcleo. |
| `design/camcraft-workbench-v2/*.html` | Artboards que ejercitan el sistema. |

Histórico: `crates/cam-ui/src/theme.rs` era la fuente de roles/paleta cuando el shell era Rust. Sus valores coinciden con el preset, pero el shell Svelte/Tauri actual **no lo consume**: si algo diverge, gana `camcraft.preset.ts`.

## Principios

1. **Canvas primero.** El viewport es la superficie más oscura/profunda; los paneles suben en la escalera de luminancia. Nada compite con la geometría.
2. **Dos señales.** `Sel` (cian) = selección/foco/estado activo. `Cut` (ámbar) = acción de corte/material/toolpath/acción primaria de fabricación. El resto es neutro o veredicto.
3. **Jerarquía de bordes, no cajas anidadas.** Los bordes comunican estructura; no se usan para decorar cada campo.
4. **Familia SolidCraft, dominio Camcraft.** Se toman patrones de shell (floating/compact, browser/inspector/command search/status), no el modelo CAD paramétrico de SolidCraft.
5. **Cromo honesto.** Un control sin comando detrás se dibuja `disabled` y dice su razón en texto (patrón de `ToolRail.svelte`), nunca un click que no hace nada ni un `⌘K` que no existe.

## Jerarquía de bordes (SolidCraft family)

| Nivel | Rol | Uso en Camcraft | Token |
| --- | --- | --- | --- |
| **Primary** | Borde exterior | Cards flotantes, paneles docked, menús/popovers, dialogs, start screen | `BorderPrimary` → `colors.border` (`#35404c` dark / `#c3ccd6` light) |
| **Secondary** | División mayor | Header/footer de panel, separación ribbon/contenido, split entre zonas principales | `BorderSecondary` → `colors.hairline` reforzado en contexto de sección (`#262d36` dark / `#dde3ea` light) |
| **Tertiary** | Separador interno | Grupos dentro de una sección, filas, divisores suaves | `colors.hairline` simple o al 70% según superficie |

No agregar bordes nuevos si `hairline`/`border` resuelven el caso.

## Color

### Dark (default)

| Rol (`colors.*`) | Valor | Uso |
| --- | --- | --- |
| `app` | `#12151a` | Fondo de app detrás de paneles |
| `canvas` | `#0d1014` | Viewport/dibujo, superficie más profunda |
| `panel` | `#171b21` | Paneles, app bar, status bar, cards docked |
| `raised` | `#1e242b` | Controles, hover, filas elevadas |
| `overlay` | `#232a32` | Popovers, menús, dialogs, cards flotantes |
| `hairline` | `#262d36` | Separador terciario/secundario sutil |
| `border` | `#35404c` | Borde primario de controles/cards |
| `textHi` | `#e7ecf3` | Títulos, valores activos, nombres |
| `text` | `#c3ccd8` | Texto normal, labels, filas |
| `textDim` | `#8b95a3` | Metadata, ayudas, unidades |
| `textOff` | `#5c6673` | Disabled/placeholder; nunca cuerpo |
| `sel` | `#6fd3e8` | Selección, foco, activo |
| `selSoft` | `rgba(111,211,232,.13)` | Wash de selección |
| `cut` | `#f5a623` | Toolpath/corte/acción primaria CAM |
| `cutSoft` | `rgba(245,166,35,.13)` | Wash de corte/primario |
| `ok` | `#5ec27f` | Válido, listo |
| `warn` | `#f0b429` | Advertencia |
| `danger` | `#f2635f` | Error/refusal |

### Light (`_light` en el preset, activado por `[data-theme=light]`)

| Rol | Valor | Rol | Valor |
| --- | --- | --- | --- |
| `app` | `#eef1f5` | `sel` | `#0d7c92` |
| `canvas` | `#f7f9fb` | `selSoft` | `rgba(13,124,146,.09)` |
| `panel` | `#ffffff` | `cut` | `#8b5100` |
| `raised` | `#f2f5f8` | `cutSoft` | `rgba(139,81,0,.08)` |
| `overlay` | `#ffffff` | `ok` | `#1f7a43` |
| `hairline` | `#dde3ea` | `warn` | `#96610a` |
| `border` | `#c3ccd6` | `danger` | `#b3342f` |
| `textHi` | `#12181f` | | |
| `text` | `#2b3440` | | |
| `textDim` | `#5f6b7a` | | |
| `textOff` | `#8b95a3` | | |

Los colores de material/stock (`StockTop/Bottom/Edge`) se mantienen para la vista 3D; no se usan como acentos de UI. Los dots `copper` (`#c47a2c`) y `drill` (`#7cc7ff`) que dibuja el artboard **no tienen token** y viven solo ahí (ver el comentario en `src/lib/ds/primitives.ts`, recipe `statusDot`).

## Tipografía

Familia (`fonts.sans`): `Inter, "Inter UI", ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`.
Mono (`fonts.mono`): `ui-monospace, SFMono-Regular, Menlo, monospace` para coordenadas, IDs, valores tabulares.

## Text styles (`textStyles.*`)

Registrados en `src/lib/ds/camcraft.preset.ts` y consumidos como `textStyle: '<name>'`.

| Token | Valor | Uso |
| --- | --- | --- |
| `hero` | 28 / 600, lh 1.15 | Pantallas vacías/start, con mucha restricción |
| `dialog` | 20 / 600, lh 1.3 | Título de modal/dialog |
| `title` | 15 / 600, lh 1.4 | Nombre de documento, sección fuerte |
| `body` | 13 / 400, lh 1.4 | Texto base |
| `label` | 12 / 500, lh 1.4 | Botones, tabs, labels de control |
| `small` | 12 / 400, lh 1.4 | Metadata, filas secundarias |
| `caption` | 11 / 500, lh 1.4, tracking `.06em`, uppercase | Encabezados de sección, chips, grupos |
| `mono` | 12 / 400 mono | Coords, Z, unidades, IDs |

`caption` es el estilo de los rótulos de grupo de una barra de comandos: ya trae mayúsculas y tracking, así que no hay que repetirlos a mano.

## Geometría

| Token | Valor | Uso |
| --- | --- | --- |
| `spacing` | 2,4,6,8,12,16,24,32 (`space.N`) | Escala única |
| `radii.control` | `4px` | Botones, inputs, chips pequeños |
| `radii.panel` | `6px` | Cards docked, paneles, filas agrupadas |
| `radii.overlay` | `8px` | Cards flotantes / popovers grandes |
| `radii.dialog` | `10px` | Modals/dialogs |
| `control-h` | 28–30 | Controles estándar (`atomButton` sm 28 / md 30) |
| `row-h` | 28–32 | Filas de lista/browser |
| `appbar-h` | 96 (34 colapsado) | Ribbon de pestañas: franja de 32 + banda de 64 |
| `status-h` | 30–34 | Status bar |
| `hairline` | 1 | Separadores y bordes finos |

`appbar-h` y `status-h` son **intención de diseño, no tokens** del preset. La altura del cromo tiene una sola
fuente: `--ribbon-h` / `--ribbon-h-collapsed` en `src/app.css`, conmutadas por `[data-ribbon='collapsed']`
en la raíz del workbench. El ribbon, los floats del browser y el inspector, el HUD del viewport y
`templates.ts` `viewport.top` la leen por `var(--ribbon-h)` y el colapso los mueve juntos. El `status-h`
sigue siendo un literal (`templates.ts`, `+page.svelte`, `StatusBar.svelte`): nadie lo pidió todavía.

## Sombras

| Token | Valor | Uso |
| --- | --- | --- |
| `shadows.float` | `0 1px 0 rgba(255,255,255,.03), 0 12px 32px rgba(0,0,0,.42)` | Única sombra del sistema: superficies flotantes (cards docked/floating, HUD). Consumida por la recipe `panel`. |

Sombra solo en superficie flotante. Una barra docked o el status bar no llevan sombra; se separan con `hairline`.

## Motion

| Valor | Fuente | Uso |
| --- | --- | --- |
| `120ms ease` | `camcraft.preset.ts` recipe `button` (`transition: all 120ms ease`); `primitives.ts` `iconButton`/`atomButton` (`background|color|border-color 120ms ease`) | Única duración/curva en uso para hover, color y borde. |

No hay tokens `durations.*`/`easings.*` propios de Camcraft: los que aparecen en `tokens.d.ts` vienen de `preset-panda`. Un estado nuevo usa `120ms ease` y nada más lento para hover.

`prefers-reduced-motion: reduce` reduce transiciones/animaciones al mínimo. Ninguna información puede depender de una animación.

## Componentes (patrones SolidCraft family)

### App bar / command bar (ribbon)

- Fondo `panel`, borde inferior `hairline`, alto `96px` — `34px` colapsado.
- Franja de pestañas de 32px: mark/producto, documento, pestaña `Home`, y a la derecha el command search y
  las acciones de tema y configuración. `Board` y `View` entran cuando tengan comandos: una pestaña vacía
  no se dibuja.
- Banda de comandos de 64px con grupos rotulados (`File`, `Board`, `Job`) y su caption al pie. El comando
  primario CAM (`Generate plan`) usa el acento `cut`; los que no tienen comando detrás van `disabled` con
  la razón en el DOM.
- Colapsado: una fila de `34px` con los mismos comandos en el mismo orden, en tamaño icono, más tema,
  configuración y el control de expandir. El colapso es del operador: la preferencia no se persiste.
- Sin `onquery` no hay búsqueda: el campo va `disabled` con su razón en texto, no un `⌘K` que promete un
  acelerador inexistente (`CommandSearch.svelte`).

### Command search

- Siempre visible o invocable; placeholder dice el alcance, no promete buscar “todo”.
- `role="search"` + `aria-label`; el hint de atajo (`KeyHint`) solo cuando el comando existe.

### Floating card

- Fondo `overlay` con leve blur opcional (en implementación; en artboard, color sólido).
- Borde `border` (primary), radio `radii.overlay`, sombra `shadows.float`.
- Header 38px: título `caption`, metadata a la derecha, acciones quietas.
- Body con padding 10–12px; scroll interno si hace falta.

### Botones y controles

| Recipe | Variantes | Tamaños |
| --- | --- | --- |
| `iconButton` | — | `sm` 24×24, `md` 30×30 |
| `atomButton` | `primary` (Cut), `secondary`, `ghost` | `sm` h28/px10/12px, `md` h30/px12/13px |
| `icon` | — | `sm` 14, `md` 16, `lg` 20 (stroke 1.6, `currentColor`) |
| `button` (preset) | `ghost`, `secondary`, `solid`, `primary`, `danger` | `sm`, `md`, `icon` |
| `statusDot` | `neutral`, `ok`, `selected`, `draft`, `cut`, `warn`, `danger` | 8px |

`focus-visible`: outline 2px `sel`, offset −1px. `disabled`: opacidad .5 + `cursor: not-allowed`, nunca solo color.

### Browser / árbol de proyecto

- Filas completas clickeables, altura ~28–32px.
- Selección con `selSoft` + texto `textHi`; nunca solo color.
- Dots de estado con significado (copper/drill/cut/ok) acompañados de texto/metadato.

### Inspector contextual

- Edita el objeto seleccionado; no compite con browser.
- Campos con label `textDim`, input `app`/`raised` + borde `border`, valor `text`.
- Veredictos como callout con borde semántico suave.

### Status bar

- Izquierda: coords/estado inmediato (mono).
- Centro/derecha: contexto, unidades, mensajes, salud.
- Chips discretos; sin ruido.

### Start screen

- Misma familia visual que el shell.
- Dos acciones claras: nuevo/abrir; recientes con nombre, path, tiempo.
- No desplaza el lenguaje a “marketing hero”.

## Accesibilidad y comportamiento

- Contraste AA mínimo en texto/controles; los contrastes vienen probados del sistema anterior y se mantienen.
- `:focus-visible` con `sel`, offset claro.
- `prefers-reduced-motion`: reducir transiciones/animaciones.
- Estados vacíos, sin resultado, error, carga y deshabilitado explícitos, cada uno con su texto.
- No depender de hover para acciones esenciales: un tooltip no es la única fuente de un label.
