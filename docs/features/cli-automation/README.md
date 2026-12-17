---
title: Feature — Automatización headless con cam-cli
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

# Automatización headless con `cam-cli`

El producto entero, sin ventana. Esta capacidad no es un comando: es el **contrato** que hace que un
script o un job de CI pueda encadenar validate → import → isolate/ncc/cutout/drill → program → export y
decidir con lo que el proceso devuelve. La CLI es la superficie de verificación de la aplicación: toda
conducta que importa tiene que ser alcanzable aquí, porque una conducta que solo existe en una ventana
no se puede probar (`src-tauri/crates/cam-cli/src/lib.rs:1-9`).

Casos de uso, uno por línea:

- Correr el pipeline completo de una placa desde un `Makefile` o un job de CI.
- Preparar la geometría (importar, aislar, despejar, recortar) sin abrir la aplicación.
- Emitir uno o varios programas con un `.pp` concreto y un destino concreto.
- Regenerar el documento (`.cmc`) o los archivos de intercambio de forma reproducible.

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    bin["main: argumentos y código de salida"]
    dispatch["cam_cli::run: despacho"]
    subgraph cmds["commands/"]
        v["validate"]
        imp["import"]
        iso["isolate / ncc / cutout"]
        drl["drill / program"]
        exp["export"]
        postp["postp validate"]
    end
    script["script: lenguaje de comandos"]
    bin --> dispatch
    dispatch --> v
    dispatch --> imp
    dispatch --> iso
    dispatch --> drl
    dispatch --> exp
    dispatch --> postp
    dispatch --> script
    script -->|"llama a las mismas funciones"| cmds
    subgraph shared["compartido"]
        failure["Failure: código y mensaje"]
        sink["write_report"]
        store["cam-store: abrir documento"]
    end
    cmds --> failure
    cmds --> sink
    cmds --> store
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `main` | Recoge argumentos, llama a la biblioteca y traduce el `Failure` a código de salida | `src-tauri/crates/cam-cli/src/main.rs:8-16` |
| `cam_cli::run` | Despacho por primer argumento; `--help` a stdout con exit 0, sin argumentos con exit 2 | `src-tauri/crates/cam-cli/src/lib.rs:240-266` |
| `Failure` | Un fallo con el código que el contrato le asigna: `input` (2), `schema` (3), `post` (4), `vectors` (5) | `lib.rs:158-217` |
| `write_report` | La única salida de un reporte: un sink que rechaza bytes se vuelve `Failure`, no un panic | `lib.rs:234-238` |
| `commands/*` | Una función por comando, llamada por el despacho **y** por `script` | `src-tauri/crates/cam-cli/src/commands/mod.rs` |
| `script` | Lenguaje de comandos línea a línea, con parámetros `$NAME` y bloques `repeat`…`end`; cada comando es un llamador, nunca una segunda implementación | `src-tauri/crates/cam-cli/src/script.rs:1-27` |

## El contrato que lo hace automatizable

Tres canales y una regla cada uno. La tabla de códigos y el detalle de cada subcomando **no** se
repiten aquí: viven en [referencia de la CLI](../../api/cli.md) (`## Códigos de salida` y
`## Subcomandos`), que es su único lugar.

1. **stdout = resultado de máquina.** El reporte de `validate`/`inspect`/`check`/`drill`, el documento,
   el CSV, el HTML o el G-code; `export` sin `--out` escribe los bytes del archivo.
2. **stderr = diagnóstico humano.** `main` escribe `error: <mensaje>` y termina con el código del
   `Failure` (`src-tauri/crates/cam-cli/src/main.rs:12-14`); una escritura anuncia `wrote <ruta> <!-- citations-check: no-symbol -->
   (<n> bytes)`; el reporte de un comando que además emite un programa va a stderr para no mezclarse con
   el G-code (`src-tauri/crates/cam-cli/src/commands/cutout.rs:379`).
3. **El código de salida es el veredicto.** `0` éxito; el resto, la clase de fallo
   ([tabla](../../api/cli.md)). `main` convierte `Failure::code` sin traducirlo, así que añadir un
   código es un cambio visible para todo script.

Reglas adicionales que sostienen automatizar:

- **Cada archivo se escribe entero o no se escribe.** Toda escritura va por un temporal exclusivo y un
  `rename` (`commands/export.rs:101-119`, reusado por `drill --out`), así que un `.nc` truncado no puede
  leerse como un programa que corre corto.
- **Un script propaga el código de su subcomando** y reescribe el mensaje como
  `line {linea}:{columna}: {mensaje}` (`Failure::at`, `lib.rs:210-215`), en la forma del diagnóstico del
  parser de `cam-post`.
- **Un script no escribe a medias**: cada mutación pasa por `Document::validate` con la línea del script
  adjunta, y un script que corre sobre el documento del shell es una sola transacción
  (`src-tauri/crates/cam-cli/src/script.rs:13-24`).
- **Sin estado oculto**: el documento llega por argumento o por la línea `open` del script; ningún
  comando lee un archivo de configuración implícito. Las rutas de biblioteca de herramientas y de
  documento también son argumentos (ver [configuración](../../operations/config.md)).
- **Los datos entran por argumentos, no por el entorno**: `--param NAME=VALUE` declara parámetros que
  el script lee como `$NAME`, y `repeat <file>` … `end` repite un bloque por fila de un CSV con sus
  columnas como `$COLUMN` (`src-tauri/crates/cam-cli/src/script.rs:1-25`). Es repetición sobre
  datos, no un lenguaje de control de flujo: no hay condicionales ni variables que el script
  asigne.

## Un comando, un solo comportamiento

`script` no reimplementa nada: sus comandos entregan los tokens al parser de flags del subcomando y
después llaman a su función de ejecución (`script.rs:1-12`). Por eso el reporte de `validate` en un
script y en la línea de comandos es literalmente el mismo texto
(`src-tauri/crates/cam-cli/src/commands/validate.rs:16-23`).

> Inferred: esta disciplina —una función por comando, dos llamadores— es lo que hace que la CLI pueda
> ser la superficie de verificación del producto y que el pánico por stdout cerrado, la escritura parcial
> y el código de salida inventado sean todos bugs que un test puede fijar. La intención se lee en los
> doc de módulo (`lib.rs:1-9`, `script.rs:1-27`); la decisión de arquitectura no está en un ADR de este
> repositorio.

## Depende de / lo usan

- **Usa**: `cam-store` (documento `.cmc`), `cam-import`, [cam-export](../export-interchange/README.md),
  `cam-ops`, [cam-post](../toolpath-generation-post/README.md), `cam-sim` (los tests simulan para
  comprobar que un programa no choca), `cam-excellon`, `cam-units`.
- **Lo usan**: CI, scripts de usuario y los propios tests de la CLI, que corren el **binario real** y
  afirman código de salida, stdout y stderr exactos y los archivos que quedan
  (`src-tauri/crates/cam-cli/tests/cli.rs:1-6`, 20 tests en ese archivo y 79 en el directorio).
- El shell de escritorio no depende de `cam-cli`; comparte las mismas funciones de biblioteca por otra
  vía (`emit_program`, `lib.rs:551`, `:580`).

## Ver también

[Flujos](flows.md) · [Referencia de la CLI](../../api/cli.md) · [Errores](../../operations/errors.md) ·
[Configuración](../../operations/config.md) · [Setup local](../../operations/local-setup.md) ·
[Exportación](../export-interchange/README.md) · [Generación](../toolpath-generation-post/README.md)

## Open questions

- `TBD (owner: TBD)`: no hay formato de máquina para los reportes —`validate`, `inspect`, `check`,
  `drill` e `isolate` escriben texto humano estable, no JSON—, así que un script que quiera leer
  conteos depende del texto. Ninguna fuente dice si se agrega una salida estructurada.
- Las preguntas abiertas del contrato de la CLI (el código `7` que la documentación de módulo promete y
  ningún constructor produce, y la diferencia entre el `--help` de `parts` y su parser) están
  registradas en [referencia de la CLI](../../api/cli.md#open-questions) y no se repiten aquí.

## Archivos opcionales que este feature no lleva

`data.md` no existe aquí: la CLI no posee entidades propias —lee y escribe el documento de `cam-model`,
que pertenece a [documento y modelo](../../architecture/c4-containers.md), y no guarda estado entre
invocaciones. `states.md` tampoco: un proceso tiene un código de salida, no un ciclo de vida con
transiciones.
