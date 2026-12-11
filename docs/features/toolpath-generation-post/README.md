---
title: Feature — Generación de toolpaths y post-proceso a G-code
owner: TBD
sources:
  - src-tauri/crates/cam-app/src/generate.rs
  - src-tauri/crates/cam-app/src/ncc.rs
  - src-tauri/crates/cam-ops/src/**
  - src-tauri/crates/cam-post/src/**
  - src-tauri/crates/cam-post/posts/**
  - src-tauri/src/program.rs
  - src-tauri/src/lib.rs
verified: 0c19419
status: current
---

# Generación de toolpaths y post-proceso a G-code

Convierte un `cam_model::Toolpath` declarativo —geometría, herramienta y operación con sus
parámetros— en el texto G-code que una máquina puede correr. Es la última milla del producto: lo que
el operador ve como «generar el programa».

Casos de uso, uno por línea:

- Emitir el documento abierto como programa y **verlo** sin escribir nada:
  `cam_program` (`src-tauri/src/lib.rs:1291-1297`).
- Emitir y **guardar** en la ruta que devolvió el diálogo del host: `cam_program_write`
  (`src-tauri/src/lib.rs:1284-1290`).
- Publicar qué post-procesador referencia el documento y si se simuló o exportó: `cam_output`
  (`src-tauri/src/lib.rs:1267-1269`).
- Emitir el mismo movimiento desde la CLI (`cam-cli cutout`, `isolate`, `ncc`, `drill`, `program`),
  que llama al **mismo** emisor (`src-tauri/crates/cam-post/src/emit.rs:79`).

Los tres comandos IPC están registrados en la lista única del host
(`src-tauri/src/lib.rs:2169-2204`) y los tres están probados contra ella. **`cam_program_write` ya lo
invoca la interfaz**: el comando `Export G-code` del ribbon (`Job`) llama `handleExportGcode`
(`src/routes/workbench/+page.svelte`), que pide el `.pp` con un diálogo de apertura y el destino con
un diálogo de guardado filtrado a `.gcode`/`.nc` —las dos rutas que `ProgramWriteRequest` espera— y
sólo entonces invoca el comando con `{ request: { postPath, outPath } }`; cerrar cualquiera de los dos
diálogos no invoca nada. `cam_program` y `cam_output` siguen sin consumidor en `src/`: la búsqueda
de esos dos nombres sobre la carpeta sólo encuentra el sufijo `_write`. El camino compartido sigue
siendo la CLI y el contrato de IPC; para el documento abierto, la acción del ribbon.

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    subgraph app["Contenedor Tauri"]
        cmd["cam_program / cam_program_write"]
        render["program::render"]
        lib["read_tool_library"]
    end
    subgraph domain["Crates de dominio"]
        gen["cam_app::generate"]
        ncc["cam_app::ncc::clear_non_copper"]
        ops["cam-ops"]
        post["cam-post"]
    end
    cmd --> render
    render --> lib
    render --> gen
    render --> post
    gen --> ncc
    gen --> ops
    gen -->|"MoveStream"| render
    render -->|"MoveStream unido"| post
    post -->|"texto G-code"| cmd
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `cam_app::generate` | Resuelve toolpath, geometría y herramienta, llama al punto de entrada de `cam-ops` y devuelve un `MoveStream` de **un** segmento | `src-tauri/crates/cam-app/src/generate.rs:227` |
| `cam_app::ncc` | Deriva la región a despejar desde el cobre que un `NonCopperClear` protege; compartido con `cam-cli ncc` | `src-tauri/crates/cam-app/src/ncc.rs` |
| `cam-ops` | Estrategias de mecanizado: `unite_copper`, `isolation_moves`, `cutout`, `mouse_bite_drills`, `drill`, `ncc_moves`, `route_stream_around_exc_areas` | `src-tauri/crates/cam-ops/src/lib.rs:20-38` |
| `cam-post::parse_post` | Parsea el dialecto `.pp` (directivas y bloques) con diagnóstico `linea:columna` | `src-tauri/crates/cam-post/src/parser.rs:13` |
| `cam-post::emit` | Emisor único y dirigido por datos: recorre el `MoveStream` y llena los bloques del post | `src-tauri/crates/cam-post/src/emit.rs:79` |
| `program::render` | Une los streams de todos los toolpaths, parsea el post **antes** de generar y emite | `src-tauri/src/program.rs:121` |

### Qué operación llega a qué estrategia

| Operación | Camino en `cam-ops` | Refusals propias |
|---|---|---|
| `Isolation` | `unite_copper` y luego `isolation_moves` | `GenerateError::Geometry`, `::Operation` |
| `Cutout` | `cutout` y, para pestañas mouse-bite, `mouse_bite_drills` | `::Operation` |
| `Drilling` | `drill` con `RetractMode::Full` | `::DwellUnsupported`, `::DrillDiameterMismatch`, `::DrillContourNotCircular` |
| `NonCopperClear` | `cam_app::ncc::clear_non_copper`, que termina en `ncc_moves` | `::Clearing` |
| `Paint`, `Panelize` | ninguna: se rechazan | `::UnsupportedOperation` |

Fuente: `src-tauri/crates/cam-app/src/generate.rs:1-42` (doc de módulo) y `:308-398` (el `match`).

## El segmento que se genera

`generate` arma **un** `MoveStream` con un solo `Segment` (`generate.rs:400-412`) y después lo rutea
alrededor de las áreas de exclusión con `cam_ops::route_stream_around_exc_areas`. El segmento toma:

- `name` del nombre del toolpath y `tool_number` del toolpath — el toolpath es quien nombra la palabra
  `T` del programa, no la herramienta;
- la forma de la herramienta: cono si la biblioteca registra `included_angle`, cilindro si no
  (`tool_shape`, `generate.rs:604-614`);
- `feed_rate`, `plunge_rate` y `spindle_speed` de los datos **medidos** de la biblioteca.

## La negativa deliberada cuando los avances no se midieron

`cam_store::tools::CuttingData` guarda avance, avance de penetración y velocidad de husillo como
`Option` a propósito: un valor que la biblioteca inventara sería un número que nadie midió. Un
`cam_ops::ToolSpec` los exige los tres. El hueco se cierra **rechazando**, no sustituyendo:
`GenerateError::MissingCuttingData` nombra la herramienta, el campo que falta y el toolpath
(`generate.rs:160-171`, construido en `tool_spec`, `generate.rs:567-595`). Los campos que puede
nombrar son `usable diameter`, `feed rate`, `plunge rate` y `spindle speed`.

La misma disciplina cubre el resto de los huecos: biblioteca no abierta (`::NoToolLibrary`),
vinculación a una herramienta ausente (`::UnknownTool` / `::UnknownToolNumber`), número de
herramienta que más de una herramienta lleva (`::AmbiguousToolNumber`, rechazado en vez de
desempatado por orden de biblioteca), diámetro de agujero que la herramienta no puede cortar
(`::DrillDiameterMismatch`, con los dos diámetros nombrados) y `dwell` que el motor de movimiento no
sabe expresar (`::DwellUnsupported`, `generate.rs:357-363`). Nunca hay un stream vacío: hay un error
con palabras. Los mensajes completos viven en [errores](../../operations/errors.md).

## El emisor único y el dialecto `.pp`

Un post-procesador es **texto**, no código: el parser y el emisor conocen las trece directivas
(`POST_NAME`, `FILE_EXTENSION`, `UNITS`, `LINE_ENDING`, `VAR`, …) y los veinte bloques de salida
(`BlockKind::ALL`, `src-tauri/crates/cam-post/src/lib.rs:144`, `:192`). Tres detalles del dialecto están <!-- citations-check: no-symbol -->
pinneados por tests porque son fáciles de equivocar (`src-tauri/crates/cam-post/src/lib.rs:20-32`):

- el conteo de decimales se escribe en la forma del dialecto, `1.4` significa *cuatro* decimales;
- un `VAR` puede llevar un quinto campo, un factor de escala aplicado antes de formatear;
- el modo `C` emite la variable solo cuando cambió; el modo `A` la emite siempre.

El emisor rechaza por nombre lo que el dialecto no puede expresar: una variable desconocida en un
bloque (`EmitError::UnknownVariable`), un arco sin bloque de arco (`::ArcsUnsupported`) y un
`Move::Helix` sin bloque helicoidal (`::HelixUnsupported`), porque un bloque de arco no lleva `[Z]` y
emitir una hélice por él cortaría un círculo plano (`emit.rs:35-77`).

Se incluyen tres dialectos como datos del proyecto, no vendorizados: `posts/grbl.pp`, `posts/marlin.pp`
y `posts/repetier.pp` (`cam-post/src/lib.rs:43-56`).

> Inferred: que el emisor sea único es deliberado —todos los caminos, app y CLI, terminan en
> `cam_post::emit`— para que un dialecto no tenga dos implementaciones. El doc de módulo de
> `cam-post` lo dice (`lib.rs:1-12`) y `cam-cli` lo repite (`cam-cli/src/lib.rs:46-57`), pero la
> decisión en sí no está en un ADR de este repositorio.

## Depende de / lo usan

- **Usa**: [documento y modelo](../../architecture/c4-containers.md), `cam-ops`, `cam-geom`,
  `cam-move`, `cam-store` (biblioteca de herramientas), `cam-units`.
- **Lo usan**: el shell Tauri (`cam_program`, `cam_program_write`), la acción `Export G-code` del
  workbench (`cam_program_write` con las rutas de los diálogos del host), la CLI headless
  ([workflow](../../api/cli.md#flujo-headless-de-trabajo)) y la simulación, que consume el
  `MoveStream` que el emisor escribiría ([simulación](../simulation-preview/README.md)).
- Las formas de los argumentos de los tres comandos IPC están en
  [contrato de IPC](../../api/tauri-ipc.md); aquí no se repiten.

## Ver también

[Flujos](flows.md) · [Contrato de IPC](../../api/tauri-ipc.md) · [Errores](../../operations/errors.md)
· [Referencia de la CLI](../../api/cli.md) · [Simulación y preview](../simulation-preview/README.md)

## Open questions

- `TBD (owner: TBD)`: `CamOutputDto` se documenta a sí mismo diciendo que el build de escritorio «no
  enlaza `cam-export` ni `cam-post`» (`src-tauri/src/lib.rs:807-810`), pero `src-tauri/Cargo.toml:32`
  sí enlaza `cam-post` —de ahí sale `cam_program`— y no enlaza `cam-export`. Ninguna fuente decide si
  lo obsoleto es el comentario o la dependencia.
- `TBD (owner: TBD)`: `cam-cli` conserva copias privadas de `emit_program` en `commands::isolate` y
  `commands::ncc`, y `commands::drill` llama a `cam_post::emit` en línea; el propio módulo lo declara
  trabajo diferido (`src-tauri/crates/cam-cli/src/lib.rs:50-57`). No hay fuente que diga si se unifican
  o se quedan.
- `TBD (owner: TBD)`: el rechazo de `Paint` y `Panelize` está justificado en el código (`Paint` no tiene
  estrategia en `cam-ops`; `Panelize` queda fuera del flujo que este generador sirve,
  `generate.rs:395-397`, `:421-445`), pero ninguna fuente dice si son rechazos permanentes o pendientes.

## Archivos opcionales que este feature no lleva

`data.md` y `states.md` no existen aquí: la generación no persiste ninguna entidad ni tiene estados —
produce texto en memoria, y los únicos payloads que salen son contrato IPC, que vive en
[`docs/api/tauri-ipc.md`](../../api/tauri-ipc.md).
