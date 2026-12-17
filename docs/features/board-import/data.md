---
title: Feature — datos de una capa importada
owner: TBD
sources:
  - src-tauri/crates/cam-import/src/folder.rs
  - src-tauri/crates/cam-import/src/document.rs
  - src-tauri/crates/cam-import/src/naming.rs
  - src-tauri/crates/cam-model/src/lib.rs
  - src-tauri/crates/cam-units/src/lib.rs
  - src-tauri/crates/cam-app/src/command.rs
verified: 0c19419
status: current
---

# Datos de una capa importada

Un import —de carpeta o de un archivo suelto— produce un `Document` cuyas capas (`Layer`) agrupan
entidades (`Entity`) con su procedencia (`Provenance`); la carpeta puede producir varias capas y un
archivo suelto produce una (`import_artifact`, `folder.rs:155`). Todo está en milímetros: la unidad interna es el milímetro y ningún
consumidor convierte mientras calcula (`cam-units/src/lib.rs:1-12`).

## Forma

```mermaid
erDiagram
    DOCUMENT ||--o{ LAYER : "layers"
    LAYER ||--|| PROVENANCE : "source"
    LAYER ||--o{ ENTITY : "entities"
    ENTITY ||--o| PROVENANCE : "source"
    DOCUMENT {
        string schema
        object board
        array toolpaths
    }
    LAYER {
        string id PK
        string name
        string role
        string side
        string color
        bool visible
    }
    ENTITY {
        string id PK
        string type
        string source
    }
    PROVENANCE {
        string file
        string format
        string date
        string hash
    }
```

Una capa por par `(role, side)` como mucho dentro de una carpeta: las capas se agrupan por ese par y
las que quedan sin entidades se descartan al final (`assemble_document`,
`src-tauri/crates/cam-import/src/folder.rs:704-785`). Un documento que ya estaba abierto conserva sus
capas y recibe las nuevas después (`merge_into_document`,
`src-tauri/crates/cam-import/src/document.rs:104`).

## Diccionario: capa

| Campo | Tipo | Significado | Valores válidos | Unidades | Quién lo escribe |
|---|---|---|---|---|---|
| `id` | string | Identificador estable; lo referencian los toolpaths | derivado de rol y lado: `copper_top`, `copper_bottom`, `copper_inner1`, `copper_inner2`, `mask_top`, `mask_bottom`, `mask`, `silk_top`, `silk_bottom`, `silk`, `outline`, `drill`, `keepout` (`folder.rs:1093`); único en el documento (`cam-model/src/lib.rs:1359`) | — | `assemble_document`; `default_layer_id` |
| `name` | string | Nombre visible, el que se lee en el navegador de objetos | *stem* del archivo de origen, o `layer` si no hay nombre, desambiguado `base (2)`, `base (3)`… (`naming.rs:24-35`); único comparando el nombre efectivo (`cam-model/src/lib.rs:1519`) | — | `assemble_document`; `file_stem_name` + `unique_layer_name` |
| `role` | enum `LayerRole` | Qué representa la capa en el tablero | `copper_top`, `copper_bottom`, `copper_inner1`, `copper_inner2`, `mask`, `silk`, `outline` (por defecto), `drill`, `keepout` (`cam-model/src/lib.rs:177`) | — | `detect_role` (`folder.rs:356`); nunca `keepout` en una carpeta: no hay detector que lo produzca |
| `side` | enum `Side` | Cara del tablero a la que pertenece | `top` (por defecto), `bottom`, `both` (`cam-model/src/lib.rs:247`) | — | `detect_role`: `Both` para `outline`, `drill` y el cobre interno, el lado del rol para el resto |
| `color` | string | Color de representación `#RRGGBB` | `#c87533` cobre superior, `#3375c8` cobre inferior, `#6ec8be`/`#aa78dc` cobre interno, `#2e8b57`/`#1e6b47` máscara, `#f0f0f0`/`#d0d0d0` serigrafía, `#ffff00` contorno, `#808080` taladro, `#ff00ff` keepout (`folder.rs:1111`) | — | `assemble_document`; `default_color` |
| `visible` | booleano | Si la capa se dibuja y se puede mecanizar | `true` al importar; después lo cambia `layer_set_visible` como un paso de historial (`command.rs:806-814`), y la geometría no se toca | — | `assemble_document`; `layer_set_visible` |
| `entities` | array | La geometría de la capa | al menos una; una capa vacía se descarta (`folder.rs:774`) | mm | `assemble_document` |
| `apertures` | array | La tabla de aperturas con la que se construyó la geometría de la capa, cada una con los flashes que estampó | sólo las que produjeron geometría, en el orden de declaración del archivo; ausente del JSON cuando está vacía (`cam-model/src/lib.rs:314,357`) | — | `parse_gerber` → `produced_apertures` (`folder.rs`) |
| `source` | objeto `Provenance` | Procedencia de la capa | ver abajo | — | `parse_layer` (`folder.rs:753`) |

## Diccionario: entidad

| Campo | Tipo | Significado | Valores válidos | Unidades | Quién lo escribe |
|---|---|---|---|---|---|
| `id` | string | Identificador único en todo el documento | `E<n>` correlativo desde `E1` por carpeta (`folder.rs:1034`); único (`cam-model/src/lib.rs:1373`) | — | `assemble_document`; en una capa dibujada, `AppState::next_entity_id` |
| `type` | string (etiqueta serrada de `EntityKind`) | Qué geometría es | `contour`, `drill`, `slot` (`cam-model/src/lib.rs:343`); una etiqueta desconocida es un error duro al cargar (`:5-15`) | — | el importador, según lo que parseó |
| `contour` | objeto | El contorno, con sus segmentos rectos y de arco | validado por `cam_geom` al leer; cerrado o abierto (los comandos de corte exigen cerrado) | mm | `parse_gerber` → `image_reporting` (`folder.rs:796`) |
| `center` | punto `{x, y}` | Centro de un agujero | finito (`cam-model/src/lib.rs:1456`) | mm | `parse_drill` (`folder.rs:881`) |
| `diameter` | número | Diámetro terminado de un agujero | `> 0`, finito; el importador nunca baja de `0.002` mm (`folder.rs:897`) | mm | `parse_drill`, desde la tabla de herramientas Excellon |
| `start`, `end` | puntos `{x, y}` | Extremos de una ranura | finitos (`cam-model/src/lib.rs:1467`) | mm | `parse_drill`; una ranura de longitud cero se importa como agujero y se avisa (`folder.rs:911-916`) |
| `width` | número | Ancho terminado de una ranura | `> 0`, finito; mínimo `0.002` mm | mm | `parse_drill` |
| `source` | objeto `Provenance` | Procedencia de la entidad | se omite del JSON cuando está vacía (`cam-model/src/lib.rs:337`) | — | `assemble_document`, copiando la de su capa |

Los toolpaths no son de esta capacidad: sus campos están en
[cam-authoring](../cam-authoring/README.md), y la operación que los une a estas entidades la valida
`Document::validate` (`cam-model/src/lib.rs:1602`).

## Diccionario: apertura

Una entrada de `layer.apertures`, en el orden en que el archivo la declara. La capa expone sólo las
aperturas que produjeron geometría: ni una que el archivo declare y nunca seleccione, ni una cuyo
único constructo se haya saltado (`produced_apertures`, `folder.rs`). Una capa de taladro Excellon, un
DXF, un SVG o una capa dibujada no tienen tabla y el campo queda ausente.

| Campo | Tipo | Significado | Valores válidos | Unidades | Quién lo escribe |
|---|---|---|---|---|---|
| `code` | número | El `D`-code que selecciona la apertura | el que declara `%ADD<n>` | — | `cam_gerber::parse` → `Aperture.code` |
| `template` | string | El tipo de apertura | `C`, `R`, `O`, `P` o el nombre de un macro `%AM` | — | `cam_gerber::parse` → `Aperture.template` |
| `parameters` | array de números | Las medidas de la plantilla, en el orden del archivo | el archivo manda: un `C` es `[diámetro]`, un macro son sus propios parámetros | las longitudes, en la unidad del archivo de origen; los parámetros de un macro son los que el macro define | `cam_gerber::parse` → `Aperture.parameters` |
| `flashes` | array de puntos `{x, y}` | Dónde se estampó (`D03`) esta apertura | posiciones finitas, en el orden del archivo de origen; ausente del JSON cuando está vacío (`cam-model/src/lib.rs:381-387`) | mm del documento | `produced_apertures` (`folder.rs:850-886`), trasladadas con la capa (`translate_apertures`, `folder.rs:1103-1119`) |

Un flash se imagea en un contorno y pierde su identidad: el contorno es la forma, no el hecho de
haber sido estampada. Guardar la posición junto a la apertura que la seleccionó es lo que permite
que la exportación Gerber vuelva a escribir el `%ADD` y el `D03` del archivo original a partir de
los datos, en vez de adivinarlos desde los contornos (`cam-model/src/lib.rs:381-387`).

## Diccionario: procedencia

| Campo | Tipo | Significado | Valores válidos | Quién lo escribe |
|---|---|---|---|---|
| `file` | string opcional | Archivo de origen | ruta completa tal como la leyó el importador | `parse_layer` (`folder.rs:715`) |
| `format` | string opcional | Formato del archivo | `gerber`, `excellon` (carpeta y archivo suelto); `dxf`, `svg` (`detect` en el import de un archivo) | `parse_layer` (`folder.rs:714`); `ImportReport::format` en el import de un archivo |
| `date` | string opcional | Fecha de la fuente | sin escribir en este build | nadie |
| `hash` | string opcional | Hash del contenido fuente | sin escribir en este build | nadie |

`Provenance::is_empty` decide si el campo se omite al serializar (`cam-model/src/lib.rs:276`), y el
comando `cam_context` publica los cuatro campos tal cual, con `null` en los ausentes
(`src-tauri/src/lib.rs:201`).

## Unidades y colocación

- **Longitudes**: `Length` es un `f64` transparente que **siempre** significa milímetros
  (`cam-units/src/lib.rs:44-66`). Un archivo en pulgadas se convierte al leer, no al calcular: Excellon
  convierte `INCH`/`M72` con 25.4 mm por pulgada (`cam-excellon/src/lib.rs:24-32`).
- **Ángulos**: `Angle` es un `f64` transparente en radianes (`cam-units/src/lib.rs:151-176`).
- **Colocación**: la geometría se traslada para que su caja empiece en
  `(PLACEMENT_MARGIN, PLACEMENT_MARGIN)` con `PLACEMENT_MARGIN = 10.0` mm, y el tablero mide la caja
  más el margen por los dos lados (`cam-import/src/document.rs:18`, `folder.rs:865-872`). Una carpeta
  usa la caja del contorno (`outline`) si existe; si no, la de toda la geometría (`folder.rs:840-858`).
- **Tolerancia de aplanado**: 0.01 mm, la del núcleo (`cam_geom::DEFAULT_CHORD`), aplicada solo a las
  curvas que no pueden seguir siendo arcos, y contada en el informe
  (`cam-import/src/lib.rs:29-45`).

## Lo que se pierde, y cómo se sabe

Nada se descarta sin decirlo: `ImportReport` cuenta contornos, curvas aplanadas, constructos
convertidos por nombre y la lista de `Skipped` con su ubicación (`cam-import/src/report.rs:15-43`).
Un archivo reconocido que no produce geometría no es un error: se cuenta como aviso y queda fuera del
documento (`folder.rs:283-288`). Una capa de taladro con una herramienta indefinida se rechaza entera,
porque un tablero con agujeros de menos llegaría a la máquina
(`folder.rs:825-831`).
