---
title: Feature — Exportación e intercambio de archivos
owner: TBD
sources:
  - src-tauri/crates/cam-export/src/**
  - src-tauri/crates/cam-export/tests/**
  - src-tauri/crates/cam-cli/src/commands/export.rs
verified: 4b193bf
status: current
---

# Exportación e intercambio de archivos

Escribe el documento como un archivo que otra herramienta —un visor, un CAD, una fresadora— puede leer:
DXF, SVG, Gerber y Excellon. Es la capacidad inversa de la importación y comparte su contrato: lo que
sale es lo que el documento tiene, y lo que un formato no puede llevar se rechaza por nombre en vez de
escribirse como una aproximación que nadie pidió (`src-tauri/crates/cam-export/src/lib.rs:1-16`).

Casos de uso, uno por línea:

- Volver a DXF o SVG el documento abierto, desde la CLI
  (`cam-cli export`, `src-tauri/crates/cam-cli/src/commands/export.rs:15`).
- Producir una capa de imagen Gerber RS-274X desde los contornos.
- Producir una tabla Excellon con herramientas, agujeros y ranuras fresadas.
- Probar que el contrato de ida y vuelta se sostiene: exportar, reimportar y comparar.

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    subgraph export["cam-export"]
        api["export_bytes y Format"]
        dxf["dxf::export"]
        svg["svg::export"]
        gerber["gerber::export"]
        excellon["excellon::export"]
    end
    doc["Document (cam-model)"] --> api
    api --> dxf
    api --> svg
    api --> gerber
    api --> excellon
    dxf --> bytes["Vec<u8> en milímetros"]
    svg --> bytes
    gerber --> bytes
    excellon --> bytes
    bytes --> cli["cam-cli export"]
    cli -->|"--out"| fs["archivo (temporal + rename)"]
    cli -->|"sin --out"| stdout["stdout"]
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `export_bytes` | Único punto de entrada: documento y formato entran, bytes salen. No toca el sistema de archivos ni muta el documento | `src-tauri/crates/cam-export/src/lib.rs:113` |
| `Format` | Los cuatro formatos con su nombre canónico, su extensión y el mapeo desde extensión o `--format` | `src-tauri/crates/cam-export/src/lib.rs:28-76` |
| `dxf::export` | `LWPOLYLINE` por contorno con su bulge, tabla de capas en orden de documento, `$INSUNITS = 4` (milímetros) | `src-tauri/crates/cam-export/src/dxf.rs:1-24` |
| `svg::export` | Un `<path>` por contorno; `A` con radios iguales y rotación nula; página en milímetros igual a los bounds del documento | `src-tauri/crates/cam-export/src/svg.rs:1-30` |
| `gerber::export` | Una región `G36`/`G37` por contorno, la tabla `%ADD` de las aperturas estándar y un `D03` por flash recordado, `FSLAX46Y46`, `MOMM`, polaridad oscura | `src-tauri/crates/cam-export/src/gerber.rs:1-36` |
| `excellon::export` | Cabecera `M48`…`%` con una línea `TnC` por diámetro; agujeros y ranuras (`M15`/`M16`) | `src-tauri/crates/cam-export/src/excellon.rs:1-20` |
| `cam-cli export` | Lee un documento, pide los bytes y los escribe con rename atómico, o los imprime | `src-tauri/crates/cam-cli/src/commands/export.rs:15-97` |

Los cuatro escritores comparten tres garantías (`cam-export/src/lib.rs:1-16`): los bytes van en
milímetros, los bulges siguen siendo bulges —el arco que el kernel tiene es el arco que el archivo
lleva, nunca una aproximación aplanada— y el mismo documento produce siempre los mismos bytes: sin orden
de hash, sin reloj, sin locale.

## Qué lleva y qué no lleva cada formato

| Formato | Extensión | Lleva | No lleva / pierde |
|---|---|---|---|
| DXF | `.dxf` | Contornos como `LWPOLYLINE`, bulges, capas con su nombre y su orden | Capas con id vacío, con espacios al borde, con caracteres de control o duplicado (se rechaza); toolpaths (no son geometría) |
| SVG | `.svg` | Un `<path>` por contorno, arcos exactos, página en milímetros | La identidad de capa —el SVG no la tiene y el round-trip lo pierde; un documento sin geometría no tiene página y se rechaza |
| Gerber | `.gbr` (`.ger`, `.gtl`, `.gbl`, `.gto`, `.gbo`, `.gts`, `.gbs`, `.gko`) | Contornos como regiones oscuras, tabla `%ADD` de las aperturas estándar y los `D03` que la capa recuerda | Identidad de capa, entidades `Drill`/`Slot` y semántica de toolpath; solo escribe contornos, y una apertura macro no re-emite su `%AM` (su geometría sale como región) |
| Excellon | `.drl` (`.xln`, `.exc`) | `Drill` y `Slot`, tabla de herramientas por diámetro único | Contornos |

Fuentes: `cam-export/src/lib.rs:28-76` (extensiones), `dxf.rs:1-30` y las negativas en
`dxf.rs:78-150`, `svg.rs:205-215` y `:400-422`, `gerber.rs:1-36`, `excellon.rs:12-20`.

## Lo que se prueba: ida y vuelta

El repositorio prueba ida y vuelta para **los cuatro** formatos, pero no por el mismo lector:

| Formato | Test que lo prueba | Lector del retorno |
|---|---|---|
| DXF | `a_document_survives_a_dxf_round_trip_with_its_layers` (`src-tauri/crates/cam-export/tests/round_trip.rs:187`) | `cam_import::import_bytes` |
| SVG | `a_document_survives_an_svg_round_trip_and_loses_its_layers` (`tests/round_trip.rs:226`), más `the_page_is_measured_in_millimetres_so_the_scale_is_one` (`:262`) y `both_formats_are_deterministic` (`:278`) | `cam_import::import_bytes` |
| Gerber | `rectangle_round_trips_through_gerber` (`tests/gerber_round_trip.rs:117`), `circle_…` (`:124`), `contour_with_arc_…` (`:131`), `document_export_gerber_round_trips` (`:149`) | `cam_gerber` |
| Excellon | `holes_round_trip_through_excellon` (`tests/excellon_round_trip.rs:18`), `slots_…` (`:63`), `document_export_excellon_round_trips` (`:90`) | `cam_excellon` |

La comparación de DXF y SVG es de **forma**, no de bytes ni de vértices
(`tests/round_trip.rs:1-14`): el lector coloca la geometría con un margen de 10 mm y re-deriva el
tamaño del job, y normaliza todo contorno cerrado a antihorario. Por eso ambos lados se teselan, se
normalizan a su propia caja y se comparan como conjuntos de puntos en las dos direcciones.

> Inferred: que Gerber y Excellon se prueben contra `cam-gerber` y `cam-excellon` y no contra
> `cam-import` sugiere que el camino de carpeta de importación compone la placa de otra manera y el
> round-trip por archivo suelto es el contrato verificable. Los tests lo dicen en su cabecera
> (`gerber_round_trip.rs:1-4`, `excellon_round_trip.rs:1-3`); la razón de diseño no está en un ADR.

## La negativa antes que la pérdida

Toda negativa es `ExportError::Refused { format, reason }` (`cam-export/src/lib.rs:82-96`) y dice qué
entidad, en qué capa y por qué el formato no puede escribirla: coordenada o bulge no finito, diámetro o
ancho no positivo, capa con nombre que el lector alteraría o descartaría, SVG sin geometría. La CLI la
convierte en `Failure::input` con el nombre del documento en el mensaje
(`cam-cli/src/commands/export.rs:53-55`), y el catálogo de errores está en
[errores](../../operations/errors.md).

`cam-cli export` añade dos negativas propias: un `--format` desconocido, nombrado en vez de adivinado
por la extensión, y un `--out` que apunta al documento que está leyendo, comparado por ruta
canónica (`export.rs:24-28`, `:57-70`).

## Depende de / lo usan

- **Usa**: `cam-model` (`Document`, `Layer`, `EntityKind`), `cam-geom` (`Contour`, `Segment`, `Arc`),
  `cam-units`.
- **Lo usan**: `cam-cli export`; los tests de ida y vuelta usan además `cam-import`, `cam-gerber` y
  `cam-excellon`. El shell Tauri **no** enlaza `cam-export`: no está en las dependencias de
  `src-tauri/Cargo.toml`, así que hoy exportar es una capacidad de la CLI.
- El flujo de comandos y sus opciones están en [referencia de la CLI](../../api/cli.md#export-document).

## Ver también

[Flujos](flows.md) · [Referencia de la CLI](../../api/cli.md) · [Errores](../../operations/errors.md) ·
[Contenedores](../../architecture/c4-containers.md) ·
[Generación y post-proceso](../toolpath-generation-post/README.md)

## Open questions

- `TBD (owner: TBD)`: `cam-cli export` rechaza un `--format` desconocido con el mensaje «export writes
  dxf or svg, not …» y exige «--format dxf or svg» (`src-tauri/crates/cam-cli/src/commands/export.rs:27`,
  `src-tauri/crates/cam-cli/src/commands/export.rs:50`), pero `Format::from_name` acepta los cuatro formatos (`src-tauri/crates/cam-export/src/lib.rs:72-78`),
  así que `--format gerber` y `--format excellon` pasan y funcionan. Ninguna fuente dice cuál de los dos
  es el contrato: el mensaje o el código.
- `TBD (owner: TBD)`: el round-trip de SVG pierde la identidad de capa y el test lo lleva en el nombre
  (`a_document_survives_an_svg_round_trip_and_loses_its_layers`,
  `src-tauri/crates/cam-export/tests/round_trip.rs:225`). Ninguna fuente dice si esa pérdida es
  aceptable para el caso de uso o si el SVG debería llevar las capas de alguna forma.

## Archivos opcionales que este feature no lleva

`data.md` y `states.md` no existen aquí: un export es una función sin estado —documento y formato
entran, bytes salen, no se persiste nada y no hay ciclo de vida que dibujar—. La tabla de arriba cubre
lo único que un diccionario de datos diría de otra forma.
