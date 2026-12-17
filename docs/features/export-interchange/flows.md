---
title: Feature — Flujo de ida y vuelta de los formatos
owner: TBD
sources:
  - src-tauri/crates/cam-export/src/**
  - src-tauri/crates/cam-export/tests/**
  - src-tauri/crates/cam-cli/src/commands/export.rs
verified: 4b193bf
status: current
---

# Flujos

## Ida y vuelta: importar → modelo → exportar → reimportar

Este flujo **no es un comando**: es el test de aceptación que el repositorio corre
(`src-tauri/crates/cam-export/tests/round_trip.rs:1-14`). El camino de la CLI se detiene en el archivo
escrito; lo que vuelve a leerlo es el test.

```mermaid
sequenceDiagram
    autonumber
    participant F as archivo.dxf / archivo.svg
    participant I as cam_import::import_bytes
    participant D as Document
    participant E as cam_export::export_bytes
    participant R as cam_import (relectura)
    participant C as comparación de forma
    F->>I: bytes del archivo
    I-->>D: documento (traslación de 10 mm, job re-derivado)
    D->>E: export_bytes(document, formato)
    E-->>F: bytes del formato
    F->>R: import_bytes de nuevo
    R-->>C: contornos leídos (cerrados normalizados a antihorario)
    E-->>C: contornos escritos
    C->>C: tesela ambos lados y compara como conjuntos de puntos
```

Lo que la comparación **no** exige, porque el lector lo cambia legítimamente:

- las coordenadas absolutas: el lector coloca la geometría con un margen de 10 mm y re-deriva el
  tamaño del job (`tests/round_trip.rs:7-9`);
- el orden de los vértices de un contorno cerrado: el lector normaliza a antihorario
  (`tests/round_trip.rs:10-11`);
- la tolerancia es `1e-3` mm, porque el lector re-deriva un bulge de dos extremos y una bandera y un
  medio giro vuelve como `0.9999999999999999` (`tests/round_trip.rs:21-24`).

Lo que sí detecta: un arco perdido, una bandera de barrido equivocada, una cuerda donde va un medio
giro, un vértice de cierre fantasma y una página desplazada (`tests/round_trip.rs:13-14`).

## El mismo viaje con los otros dos lectores

Gerber y Excellon no vuelven por `cam-import`: vuelven por sus propios parsers.

```mermaid
sequenceDiagram
    autonumber
    participant D as Document
    participant E as cam_export
    participant P as cam_gerber::parse / cam_excellon::parse
    participant U as imagen del archivo
    D->>E: export_bytes(document, Gerber)
    E-->>P: RS-274X con regiones G36/G37
    P->>U: image() de las regiones
    U-->>U: comparar con los contornos escritos
    D->>E: export_bytes(document, Excellon)
    E-->>P: tabla de herramientas, agujeros y ranuras
    P-->>P: comparar diámetros, número de impactos y posiciones
```

El contrato de Gerber es explícitamente **geométrico**: exportar, parsear, imagear y comparar la
región resultante con los contornos escritos dentro de tolerancia
(`src-tauri/crates/cam-export/src/gerber.rs:32-36`). Además de las regiones, el escritor re-emite la
tabla `%ADD` de las aperturas estándar y un `D03` por cada flash que la capa guardó: sin eso un flash
saldría sólo como la región en que se imageó y el archivo ya no diría lo que decía el original
(`gerber.rs:1-30`, `:120-135`, `:143-190`). El de Excellon compara diámetros de herramienta,
número de impactos y posiciones (`excellon.rs:17-20`).

## Exportar desde la CLI

```mermaid
sequenceDiagram
    autonumber
    actor U as Usuario o script
    participant C as cam-cli export
    participant S as cam-store
    participant E as cam-export
    participant F as disco
    U->>C: export plano.cmc --format dxf [--out ruta]
    C->>S: abrir el documento
    C->>E: export_bytes(document, formato)
    alt --out presente
        C->>F: temporal exclusivo + rename
        C-->>U: "wrote ruta (N bytes)" por stderr, exit 0
    else sin --out
        C-->>U: los bytes por stdout
    end
```

Garantías de este camino, todas en `src-tauri/crates/cam-cli/src/commands/export.rs`:

- el destino se escribe entero o no se escribe: los bytes van a un temporal en el directorio del
  destino y un `rename` los publica (`src-tauri/crates/cam-cli/src/commands/export.rs:101-118`);
- el nombre del temporal no se deriva del destino, así que un symlink dejado en el nombre que un
  nombre derivado habría usado no redirige la escritura (`src-tauri/crates/cam-cli/src/commands/export.rs:122-138`, y su test
  `export_does_not_write_through_a_symlink_left_at_its_temporary_path`,
  `src-tauri/crates/cam-cli/tests/cli.rs:334`);
- `--out` no puede ser el documento que se está leyendo (`src-tauri/crates/cam-cli/src/commands/export.rs:57-70`);
- sin `--out` los bytes van a stdout con `write_all` en vez de `print!`, que haría panic sobre una
  tubería cerrada y convertiría `export | head` en un exit 101 (`src-tauri/crates/cam-cli/src/commands/export.rs:78-85`).

## Falla

Un export que el formato no puede llevar responde `ExportError::Refused` y la CLI lo convierte en
`Failure::input` con el nombre del documento: exit `2` y sin archivo, porque `export_bytes` corre antes
de que se cree cualquier temporal (`src-tauri/crates/cam-cli/src/commands/export.rs:51-55`). La lista de
variantes y sus mensajes está en [errores](../../operations/errors.md).
