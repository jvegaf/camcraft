---
title: Feature — importación de tablero y geometría
owner: TBD
sources:
  - src-tauri/crates/cam-import/src/**
  - src-tauri/crates/cam-gerber/src/**
  - src-tauri/crates/cam-excellon/src/**
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/src/lib.rs
verified: 0c19419
status: current
---

# Importación de tablero y geometría

Convierte archivos de fabricación ajenos en geometría en milímetros dentro de un documento: Gerber
RS-274X, taladro Excellon, DXF y SVG, y una carpeta entera de fabricación como tablero.

Casos de uso, uno por línea:

- **Carpeta de fabricación** → un tablero con capas por rol y lado (`import_folder`,
  `src-tauri/crates/cam-import/src/folder.rs:112`). Es lo que la interfaz ofrece con *Open board
  sources* (`src/lib/components/organisms/RibbonToolbar.svelte:290`) y con lo que arranca *New*
  (`src/routes/workbench/+page.svelte:176-180`): los dos, y el botón `Open board folder` del estado
  vacío (`src/lib/components/organisms/BoardEmptyState.svelte:111`), llegan al mismo manejador
  `handleOpenBoardSources` (`src/routes/workbench/+page.svelte:95-112`).
- **Un archivo vectorial** DXF o SVG → un documento nuevo (`into_document`, o
  `into_document_with(role, side)` para fijar el rol), o capas añadidas a uno existente
  (`import_into_document`).
- **Un archivo Gerber o Excellon suelto** no tiene entrada propia: solo se importa dentro de una
  carpeta, que es donde se detecta su rol (`detect_role`, `folder.rs:243`).

## Componentes (C4 nivel 3)

```mermaid
flowchart TB
    subgraph import["cam-import"]
        detect["detect_role: por nombre y por contenido"]
        folder["import_folder"]
        assemble["assemble_document"]
        fmtdetect["detect: extensión y firma"]
        single["into_document / import_into_document"]
        report["ImportReport: lo que se saltó y por qué"]
    end
    gerber["cam-gerber: RS-274X"]
    excellon["cam-excellon: taladro"]
    dxf["dxf.rs (ASCII)"]
    svg["svg.rs (subconjunto)"]
    model["cam_model: Layer, LayerRole, Side, Provenance"]
    detect --> folder
    folder --> gerber
    folder --> excellon
    folder --> assemble
    gerber --> report
    excellon --> report
    fmtdetect --> dxf --> single
    fmtdetect --> svg --> single
    single --> model
    assemble --> model
```

| Componente | Responsabilidad | Código |
|---|---|---|
| `detect_role` | Decide el rol y el lado de un archivo por nombre y, si el nombre no basta, por contenido (atributo `%TF.FileFunction%`, firma `M48`) | `src-tauri/crates/cam-import/src/folder.rs:243` | <!-- citations-check: no-symbol -->
| `import_folder` | Lee el directorio ordenado por nombre, agrupa, parsea, mide cada capa y ensambla el documento | `folder.rs:112` |
| `parse_gerber` / `parse_drill` | Llaman a los lectores y convierten lo que devuelven en `EntityKind` | `folder.rs:611`, `:637` |
| `cam_gerber::parse` + `image_reporting` | Dialecto KiCad de RS-274X; devuelve contornos y **qué se saltó** | `src-tauri/crates/cam-gerber/src/lib.rs:1` |
| `cam_excellon::parse` | Tabla de herramientas, agujeros y ranuras; unidades `METRIC`/`INCH` convertidas a mm | `src-tauri/crates/cam-excellon/src/lib.rs:1-40` |
| `cam_import::detect` | Formato de un archivo suelto: extensión primero, firma después | `src-tauri/crates/cam-import/src/lib.rs:208` |
| `merge_into_document` | Añade las capas de un documento a otro, sin tocar lo que ya había | `src-tauri/crates/cam-import/src/document.rs:104` |

Los campos de lo importado —capa, entidad, procedencia, unidades— están en
[docs/features/board-import/data.md](data.md). Las formas de los argumentos de
`open_board_sources` (`src-tauri/src/lib.rs:1134-1140`, implementación en `:1002-1038`) están en
[docs/api/tauri-ipc.md](../../api/tauri-ipc.md), junto con su código de rechazo,
`board_sources_import_failed`.

## Detección de rol y de lado

El nombre manda y el contenido confirma. La decisión completa está en
`detect_role` (`folder.rs:243`) y sus dos mitades:

- **Por nombre** (`detect_role_by_name`, `folder.rs:256`): extensiones y familias de nombres conocidas,
  de la más específica a la más general —máscara y serigrafía antes de cobre genérico—. Resultado:
  `CopperTop/Top`, `CopperBottom/Bottom`, `Mask` y `Silk` por lado, `Outline/Both` y `Drill/Both`.
- **Por contenido** (`detect_role_by_content`, `folder.rs:487`): el atributo `%TF.FileFunction,…%`
  de Gerber X2 mapea `profile`, `copper`, `soldermask`, `legend`/`silkscreen` y `plated`/`drill` a los
  mismos roles; una firma `M48` con unidades declara una capa de taladro.

`Detection` declara **cómo** se decidió —`Name`, `Content`, `NameAndContent` o `Unrecognized`
(`folder.rs:48`)—, y una discrepancia no se resuelve en silencio: el nombre gana y el resultado queda
como `Name`. Si ninguna mitad reconoce el archivo, va a `unrecognized` y no al documento
(`folder.rs:149`).

## Qué acepta y qué rechaza

`import_folder` (`folder.rs:112-212`) recorre **solo** el primer nivel del directorio, ordenado por
nombre de archivo, y salta lo que no es un archivo (`read_dir_sorted`, `folder.rs:221-240`; `:125-127`).

| Entrada | Resultado | Código |
|---|---|---|
| Archivo regular que `detect_role` reconoce y parsea | entra como capa | `folder.rs:171-174` |
| Archivo reconocido por el nombre pero no por el contenido (o al revés) | entra con la decisión que ganó; la discrepancia no se resuelve en silencio | `folder.rs:243-255` |
| Archivo no reconocido | no entra; se cuenta en `unrecognized` | `folder.rs:148-151` |
| Archivo reconocido que falla al parsear | no entra; va a `warnings` con el motivo | `folder.rs:184-191` |
| Archivo reconocido que no produce geometría | no produce capa; va a `warnings` y suma al contador de archivos importados | `folder.rs:175-183` |
| Archivo ilegible | no entra; va a `warnings` y a `unrecognized` | `folder.rs:133-140` |
| Directorio que no se puede leer | **rechaza la llamada entera**: `ImportError::Io` | `folder.rs:221-225` |
| Directorio sin ninguna capa importable, o cuyas capas no dejan caja | **rechaza la llamada entera**: `ImportError::NothingImported` | `folder.rs:195-200`, `:725-730` |

Un fallo de importación no toca el documento abierto: el host parsea antes de tomar el cerrojo del
estado ([flows](flows.md)). La interfaz no interpreta el código: escribe el rechazo en la barra de
estado (`src/routes/workbench/+page.svelte:109-111`).

## Procedencia

Cada capa y cada entidad llevan `Provenance` (`cam-model/src/lib.rs:259`). La carpeta escribe `file`
(ruta completa del archivo) y `format` (`gerber` o `excellon`) en `parse_layer`
(`folder.rs:595-600`). `date` y `hash` **no los escribe nadie** en este build: se documentan como
ausencia, no se inventan.

## Depende de / lo usan

- Usa: `cam-gerber`, `cam-excellon`, `cam-geom` (contornos, booleanos, transformaciones), `cam-model`,
  `cam-units`.
- Lo usan: el comando IPC `open_board_sources` (`src-tauri/src/lib.rs:1135`) y `cam-cli import`
  (`src-tauri/crates/cam-cli/src/commands/import.rs:61`).
- Lo consume [cam-authoring](../cam-authoring/README.md): los toolpaths se autorizan sobre las capas
  que este import produce.

## Archivos opcionales de esta carpeta

- `flows.md`: sí, el flujo de una carpeta sobre un documento ya abierto tiene camino de fallo propio.
- `states.md`: **no**. Una importación no tiene estados: es una llamada que devuelve un documento o un
  error, y el documento importado no cambia de estado por haberlo sido. El estado del documento que la
  recibe es de [document-workspace/states.md](../document-workspace/states.md).

## Ver también

[Data](data.md) · [Flows](flows.md) · [document-workspace](../document-workspace/README.md) ·
[cam-authoring](../cam-authoring/README.md)
