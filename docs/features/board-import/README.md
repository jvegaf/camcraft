---
title: Feature — importación de tablero y geometría
owner: TBD
sources:
  - src-tauri/crates/cam-import/src/**
  - src-tauri/crates/cam-gerber/src/**
  - src-tauri/crates/cam-excellon/src/**
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/src/lib.rs
verified: 4b193bf
status: current
---

# Importación de tablero y geometría

Convierte archivos de fabricación ajenos en geometría en milímetros dentro de un documento: Gerber
RS-274X, taladro Excellon, DXF y SVG, y una carpeta entera de fabricación como tablero.

Casos de uso, uno por línea:

- **Carpeta de fabricación** → un tablero con capas por rol y lado (`import_folder`,
  `src-tauri/crates/cam-import/src/folder.rs:112`). Es lo que la interfaz ofrece con *Open board
  sources* (`src-tauri/src/lib.rs:973`).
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
| `detect_role` | Decide el rol y el lado de un archivo por nombre y, si el nombre no basta, por contenido (atributo `%TF.FileFunction%`, firma `M48`) | `src-tauri/crates/cam-import/src/folder.rs:243` |
| `import_folder` | Lee el directorio ordenado por nombre, agrupa, parsea, mide cada capa y ensambla el documento | `folder.rs:112` |
| `parse_gerber` / `parse_drill` | Llaman a los lectores y convierten lo que devuelven en `EntityKind` | `folder.rs:611`, `:637` |
| `cam_gerber::parse` + `image_reporting` | Dialecto KiCad de RS-274X; devuelve contornos y **qué se saltó** | `src-tauri/crates/cam-gerber/src/lib.rs:1` |
| `cam_excellon::parse` | Tabla de herramientas, agujeros y ranuras; unidades `METRIC`/`INCH` convertidas a mm | `src-tauri/crates/cam-excellon/src/lib.rs:1-40` |
| `cam_import::detect` | Formato de un archivo suelto: extensión primero, firma después | `src-tauri/crates/cam-import/src/lib.rs:208` |
| `merge_into_document` | Añade las capas de un documento a otro, sin tocar lo que ya había | `src-tauri/crates/cam-import/src/document.rs:104` |

Los campos de lo importado —capa, entidad, procedencia, unidades— están en
[docs/features/board-import/data.md](data.md). Las formas de los argumentos de
`open_board_sources` están en [docs/api/tauri-ipc.md](../../api/tauri-ipc.md); su código de error,
`board_sources_import_failed`, en el [catálogo de errores](../../operations/errors.md).

## Detección de rol y de lado

El nombre manda y el contenido confirma. La decisión completa está en
`detect_role` (`folder.rs:239`) y sus dos mitades:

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

## Procedencia

Cada capa y cada entidad llevan `Provenance` (`cam-model/src/lib.rs:259`). La carpeta escribe `file`
(ruta completa del archivo) y `format` (`gerber` o `excellon`) en `parse_layer`
(`folder.rs:595-600`). `date` y `hash` **no los escribe nadie** en este build: se documentan como
ausencia, no se inventan.

## Depende de / lo usan

- Usa: `cam-gerber`, `cam-excellon`, `cam-geom` (contornos, booleanos, transformaciones), `cam-model`,
  `cam-units`.
- Lo usan: el comando IPC `open_board_sources` (`src-tauri/src/lib.rs:858`) y `cam-cli import`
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
