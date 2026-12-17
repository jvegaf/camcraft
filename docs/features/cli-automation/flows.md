---
title: Feature — Flujos de automatización headless
owner: TBD
sources:
  - src-tauri/crates/cam-cli/src/lib.rs
  - src-tauri/crates/cam-cli/src/main.rs
  - src-tauri/crates/cam-cli/src/commands/**
  - src-tauri/crates/cam-cli/src/script.rs
  - src-tauri/crates/cam-cli/tests/**
verified: 4b193bf
status: current
---

# Flujos

## El pipeline que un script encadena

El recorrido comando por comando —incluidas las opciones de cada uno— está en
[referencia de la CLI](../../api/cli.md#flujo-headless-de-trabajo); aquí se documenta lo que un
automatizador necesita: qué sale por cada canal y cómo se corta la cadena.

```mermaid
sequenceDiagram
    autonumber
    actor CI as Script o CI
    participant V as cam-cli validate
    participant I as cam-cli import
    participant O as cam-cli isolate / ncc / cutout
    participant D as cam-cli drill / program
    participant E as cam-cli export
    participant FS as archivos
    CI->>V: documento .cmc
    V-->>CI: "valid: N layer(s) …" stdout, exit 0
    CI->>I: plano.dxf --out plano.cmc
    I-->>CI: reporte stdout y "wrote …" stderr, exit 0
    CI->>O: plano.cmc --diameter … --post grbl.pp --out aislado.nc
    O-->>CI: reporte stderr, G-code en el archivo, exit 0
    CI->>D: program plano.cmc --drill plano.drl … --out board.nc
    D-->>CI: reporte de impactos y movimientos stderr, exit 0
    CI->>E: plano.cmc --format dxf --out plano.dxf
    E-->>CI: "wrote …" stderr, exit 0
    alt cualquier paso falla
        V-->>CI: "error: …" stderr y exit distinto de 0
        Note over CI: la cadena se corta aquí, sin archivo parcial
    end
```

El `alt` de un diagrama de secuencia no puede envolver a todos los participantes sin mentir sobre el
orden; en el código, la regla es una sola: **cualquier** paso que devuelve `Err` termina el proceso con
`error: <mensaje>` en stderr y el código del `Failure`, y una escritura que no se completó no deja
destino a medias (`src-tauri/crates/cam-cli/src/main.rs:8-16`,
`src-tauri/crates/cam-cli/src/commands/export.rs:101-119`).

Lo que un script puede leer y lo que no:

| Canal | Contenido | Fuente |
|---|---|---|
| stdout | el resultado de máquina del comando | [referencia de la CLI](../../api/cli.md#contrato-de-flujo) |
| stderr | `error: …`, `wrote … (N bytes)` y el reporte de un comando que emite programa | `src-tauri/crates/cam-cli/src/commands/cutout.rs:379` |
| exit code | `0` o la clase de fallo; sin traducción en `main` | `src-tauri/crates/cam-cli/src/main.rs:13` |
| archivos | destino de `--out`, escrito por rename atómico | `src-tauri/crates/cam-cli/src/commands/export.rs:101-119` |

Un script que quiera el G-code en una tubería en vez de en un archivo usa el comando sin `--out`, y
entonces stdout lleva **solo** el programa: el reporte se va a stderr justamente para no corromperlo
(`cutout.rs:198-227` y `:379`).

## El lenguaje de comandos como transacción

`cam-cli script` es la forma de automatizar varias mutaciones sobre un mismo documento sin inventar un
lenguaje de programación: una orden por línea, sin condicionales ni variables que el script asigne,
porque el estado es el documento (`src-tauri/crates/cam-cli/src/script.rs:1-25`). Dos extensiones
mantienen esa forma: los parámetros `$NAME` que llegan de `--param NAME=VALUE`, y el único bloque,
`repeat <file>` … `end`, que repite su cuerpo una vez por fila de un CSV con las columnas de la fila en
scope. Es repetición sobre datos, no control de flujo (`src-tauri/crates/cam-cli/src/script.rs:414-640`,
`:642-690`).

```mermaid
sequenceDiagram
    autonumber
    actor U as Script
    participant S as cam_cli::script
    participant CMD as función del subcomando
    participant DOC as Document
    participant D as Document::validate
    U->>S: script plano.cam
    S->>S: leer el documento con la línea `open`
    loop cada línea
        S->>CMD: tokens al parser del subcomando
        CMD->>DOC: mutación
        CMD->>D: validate con la línea adjunta
        alt rechazo
            D-->>S: Failure con código y `line L:C: …`
            S-->>U: error por stderr, exit del subcomando
        else aceptado
            CMD-->>S: reporte
            S-->>U: reporte por la misma salida que el comando
        end
    end
    S->>DOC: save de la línea `save`
```

Dos variantes del mismo motor:

- `run_script_to` lee el documento de la línea `open` y lo escribe con `save`
  (`src-tauri/crates/cam-cli/src/script.rs:147`).
- `run_script_on` muta un documento que ya es del llamador —el del shell— como **una transacción**, y
  rechaza `open` y `save` por nombre: un archivo que no leyó no es suyo para escribirlo
  (`script.rs:179`).

## Determinismo y repetibilidad

- Un reporte es texto, no una medición: `write_report` es el único camino de salida y no interpola
  tiempo ni entorno (`src-tauri/crates/cam-cli/src/lib.rs:234-238`).
- Las cifras de milímetros se formatean por `cam-units` con tres decimales, así que no dependen del
  locale (`lib.rs:352-355`).
- Un export repetido da los mismos bytes: el mismo documento y el mismo formato producen el mismo
  archivo (`src-tauri/crates/cam-export/tests/round_trip.rs:276-290`), lo que hace comparables dos
  corridas de CI.
- Los tests de la CLI corren el binario real y fijan código de salida, stdout, stderr y los archivos que
  quedan: son la prueba de que este contrato no se movió
  (`src-tauri/crates/cam-cli/tests/cli.rs:1-6`).
