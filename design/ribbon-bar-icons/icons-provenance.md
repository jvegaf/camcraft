# Procedencia de iconos — ribbon bar (tarea 137)

Registro por dirección, icono, fuente, versión, URL, estado HTTP y licencia.
Ningún artboard carga recursos remotos en runtime: todos los SVG están inline.
Las URLs de abajo son las fuentes usadas para obtener la geometría (vía `curl -sL`).

**Adopción (137 T4, dirección elegida: 02 — pictogramas sólidos).** Los 13 glifos de la dirección 02 se incorporaron a `src/lib/components/atoms/icons.ts` como datos de path en su `viewBox` nativo `0 0 256 256` (sin reescalado a mano). Las claves `IconName` no cambian. Fuente: Phosphor `@phosphor-icons/core@2.1.1` (MIT, peso `fill`); `save-as` es el único glifo sin equivalente upstream y está dibujado a mano en el mismo lenguaje sólido.

## Dirección 01 — Contorno Lucide (`01-outline-lucide.html`)

- Paquete: `lucide-static`
- Versión: `1.90.0` (resuelta en unpkg)
- Licencia: ISC (Lucide)
- Estilo aplicado en el artboard: `viewBox="0 0 24 24"`, `fill="none"`, `stroke="currentColor"`, `stroke-width="1.75"`, `stroke-linecap="round"`, `stroke-linejoin="round"` (stroke-width ajustado de 2 a 1.75 según la spec de la dirección).

| Icono (nombre Camcraft) | Icono fuente | URL | HTTP | Nota |
|---|---|---|---|---|
| arrow-right | arrow-right | https://unpkg.com/lucide-static@1.90.0/icons/arrow-right.svg | 200 | |
| export-file | file-down | https://unpkg.com/lucide-static@1.90.0/icons/file-down.svg | 200 | Mapea "Export G-code" (documento con flecha hacia abajo). |
| folder | folder | https://unpkg.com/lucide-static@1.90.0/icons/folder.svg | 200 | |
| import | import | https://unpkg.com/lucide-static@1.90.0/icons/import.svg | 200 | Mapea "Open board sources" (importar al proyecto). |
| layers | layers | https://unpkg.com/lucide-static@1.90.0/icons/layers.svg | 200 | |
| origin | crosshair | https://unpkg.com/lucide-static@1.90.0/icons/crosshair.svg | 200 | |
| plus | plus | https://unpkg.com/lucide-static@1.90.0/icons/plus.svg | 200 | |
| save | save | https://unpkg.com/lucide-static@1.90.0/icons/save.svg | 200 | |
| save-as | (dibujado a mano) | — | N/A | No existe `save-as` en Lucide. Dibujado a mano en lenguaje Lucide (trazo redondo, 24×24): cuerpo de disquete abierto a la derecha + lápiz, siguiendo el concepto del `save-as` actual. |
| search | search | https://unpkg.com/lucide-static@1.90.0/icons/search.svg | 200 | |
| settings | settings | https://unpkg.com/lucide-static@1.90.0/icons/settings.svg | 200 | |
| theme | moon | https://unpkg.com/lucide-static@1.90.0/icons/moon.svg | 200 | |
| tool-library | wrench | https://unpkg.com/lucide-static@1.90.0/icons/wrench.svg | 200 | Metáfora de herramienta; el nombre real se mantiene como `tool-library`. |

Iconos de cromo (no son `IconName` del ribbon, pero aparecen en el artboard): chevron up/down para colapsar/expandir, dibujados con la misma geometría de trazo Lucide (mismo estilo).

## Dirección 02 — Pictogramas sólidos (`02-solid-pictograms.html`)

- Paquete: `@phosphor-icons/core`
- Versión: `2.1.1` (resuelta en unpkg)
- Licencia: MIT (Phosphor Icons)
- Estilo aplicado en el artboard: `viewBox="0 0 256 256"`, `fill="currentColor"`, sin trazo (peso `fill`).

| Icono (nombre Camcraft) | Icono fuente | URL | HTTP | Nota |
|---|---|---|---|---|
| arrow-right | arrow-right-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/arrow-right-fill.svg | 200 | |
| export-file | file-arrow-down-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/file-arrow-down-fill.svg | 200 | Mapea "Export G-code". |
| folder | folder-simple-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/folder-simple-fill.svg | 200 | Se usó `folder-simple` (silueta más limpia en sólido). `folder-fill` (200) también existe. |
| import | tray-arrow-down-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/tray-arrow-down-fill.svg | 200 | Mapea "Open board sources" (bandeja con flecha de entrada). Distinto de export-file. |
| layers | stack-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/stack-fill.svg | 200 | `layers-fill` devolvió 404 en `assets/fill/layers-fill.svg` (también 404 en `assets/regular/layers-regular.svg` y `assets/bold/layers-bold.svg`); se usó `stack-fill` (nombre Phosphor para el concepto de capas apiladas). |
| origin | crosshair-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/crosshair-fill.svg | 200 | |
| plus | plus-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/plus-fill.svg | 200 | |
| save | floppy-disk-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/floppy-disk-fill.svg | 200 | |
| save-as | (dibujado a mano) | — | N/A | No existe un "save as" directo en Phosphor fill. Dibujado a mano en lenguaje sólido (256×256): disquete con esquina inferior derecha abierta + lápiz, coherente con el peso fill. |
| search | magnifying-glass-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/magnifying-glass-fill.svg | 200 | |
| settings | gear-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/gear-fill.svg | 200 | |
| theme | moon-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/moon-fill.svg | 200 | |
| tool-library | wrench-fill | https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/wrench-fill.svg | 200 | |

Iconos de cromo: chevron up/down tomados de `caret-up-fill` / `caret-down-fill` de Phosphor (misma familia). Verificación:
- https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/caret-up-fill.svg → 200
- https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/caret-down-fill.svg → 200

## Dirección 03 — Mecanizado mono (`03-machined-mono.html`)

- Fuente: dibujado a mano para Camcraft (sin paquete externo).
- Licencia: obra del proyecto (mismo contexto que el artboard).
- Estilo: `viewBox="0 0 24 24"`, `fill="none"`, `stroke="currentColor"`, `stroke-width="2"`, `stroke-linecap="square"`, `stroke-linejoin="miter"`, geometría facetada (sin curvas orgánicas).

| Icono (nombre Camcraft) | Fuente | HTTP | Nota |
|---|---|---|---|
| arrow-right | dibujado a mano | N/A | Flecha recta con punta en inglete. |
| export-file | dibujado a mano | N/A | Documento con esquina chaflanada y flecha de bajada. |
| folder | dibujado a mano | N/A | Carpeta rectangular con pestaña escalonada. |
| import | dibujado a mano | N/A | Flecha de entrada sobre bandeja. |
| layers | dibujado a mano | N/A | Tres placas apiladas (rombos). |
| origin | dibujado a mano | N/A | Octágono + cruz (retícula de origen). |
| plus | dibujado a mano | N/A | Cruz recta. |
| save | dibujado a mano | N/A | Disquete geométrico. |
| save-as | dibujado a mano | N/A | Disquete geométrico + lápiz facetado. |
| search | dibujado a mano | N/A | Lente octogonal + mango recto. |
| settings | dibujado a mano | N/A | Tuerca/engranaje hexagonal facetado. |
| theme | dibujado a mano | N/A | Luna facetada (segmentos rectos). |
| tool-library | dibujado a mano | N/A | Llave geométrica. |

## Verificación de fetch (resumen)

Comandos ejecutados (captura reproducible):
- `curl -sL -o /tmp/lucide-<name>.svg -w '%{http_code}' https://unpkg.com/lucide-static@1.90.0/icons/<name>.svg`
- `curl -sL -o /tmp/ph-<name>.svg -w '%{http_code}' https://unpkg.com/@phosphor-icons/core@2.1.1/assets/fill/<name>-fill.svg`

Resultados observados (HTTP): todos los iconos Lucide listados = 200; todos los iconos Phosphor fill listados = 200; `layers-fill` = 404 (sustituido por `stack-fill`, 200). No hubo otros 404 en los iconos usados.
