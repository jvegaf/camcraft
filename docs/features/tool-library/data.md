---
title: Feature — esquema de la biblioteca de herramientas
owner: TBD
sources:
  - src-tauri/crates/cam-store/src/tools.rs
  - src-tauri/crates/cam-store/src/tool_edit.rs
  - src-tauri/crates/cam-store/src/tool_file.rs
  - src-tauri/crates/cam-store/src/lib.rs
verified: 4b193bf
status: current
---

# Esquema de la biblioteca de herramientas

Ocho tablas en `tools.sqlite`: siete de esquema funcional y una de control de migraciones. Todo lo de
esta página sale de `MIGRATIONS` (`src-tauri/crates/cam-store/src/tools.rs:39-127`) y de la tabla
`migration` que crea `ToolLibrary::migrate` (`tools.rs:598`).

Las migraciones son **solo hacia adelante** y se aplican en una transacción cada una, anotando versión,
nombre y un digest FNV-1a del SQL (`tools.rs:623-660`, `checksum` en `:1123`). La versión 1 siembra las
seis tablas funcionales; la 2 añade `custom_attributes` a `tool_geometry`, crea `tool_name_format` y un
índice; la 3 añade dos columnas de longitud a `tool_geometry` (`head_version() == 3`, `tools.rs:128`).

## Forma

```mermaid
erDiagram
    tool_geometry ||--o{ tool_entity : "tool_geometry_id"
    tool_cutting_data ||--o{ tool_entity : "tool_cutting_data_id"
    material |o--o{ tool_entity : "material_id, NULL"
    machine |o--o{ tool_entity : "machine_id, NULL"
    tool_geometry |o--o{ tool_tree_entry : "tool_geometry_id, NULL"
    tool_tree_entry |o--o{ tool_tree_entry : "parent_group_id, NULL"
```

`tool_name_format` y `migration` no tienen relación declarada con nadie. Las columnas `*_id` son
**texto suelto sin `REFERENCES`**: el esquema no declara claves ajenas y SQLite no las comprueba, así
que la integridad la sostiene el código que escribe (`write_tool`, `tool_edit.rs:327`).

## `tool_geometry` — 14 columnas

La geometría de la herramienta. Es la tabla que nombra la identidad: `id` es lo que un `Toolpath`
guarda en `tool_id`.

| Columna | Tipo | Significado | Valores válidos | Unidades | Migración | Escritor |
|---|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad estable de la geometría | libre; `tool-<n>` en lo que crea la aplicación (`src-tauri/src/lib.rs:1681`) | — | v1 | `put_geometry`, `write_tool` |
| `name_format` | TEXT NOT NULL | Plantilla del nombre visible; guarda tanto una plantilla como un nombre plano | texto arbitrario; la forma la decide `rendered_name` (`tool_edit.rs:782`) | — | v1 | ídem |
| `notes` | TEXT | Notas libres | **siempre NULL**: los dos escritores no lo rellenan | — | v1 | nadie |
| `tool_type` | INTEGER NOT NULL | El tipo de herramienta, como código | `1`…`7` = `ToolKind::raw`; `0` = `LEGACY_RAW`, «quien escribió no lo dijo» (`tools.rs:148-270`) | — | v1 | `put_geometry`, `write_tool` |
| `units` | INTEGER NOT NULL | Unidades en que se escribió la geometría | `0` = mm, `1` = pulgadas (`encode_units`, `tools.rs:1133`); las longitudes guardadas son **siempre** milímetros | — | v1 | ídem |
| `diameter` | REAL | Diámetro de corte | `> 0` para una herramienta válida (`ToolProblem::NoDiameter`, `DiameterNotPositive`) | mm | v1 | ídem |
| `included_angle` | REAL | Ángulo incluido de una punta | `> 0` y `< 180` (`AngleOutOfRange`); se guarda en **grados** (`Angle::degrees`) | ° | v1 | ídem |
| `flat_diameter` | REAL | Ancho del plano en la punta de un cono | `>= 0` | mm | v1 | ídem |
| `num_flutes` | INTEGER | Número de filos | `>= 1` (`FlutesNotPositive`) | — | v1 | ídem |
| `flute_length` | REAL | Longitud útil de filo | `> 0`; no puede exceder `overall_length` (`OverallShorterThanFlute`) | mm | v1 | ídem |
| `tip_radius` | REAL | Radio de punta de una fresa de nariz esférica o de radio de esquina | `> 0`; exactamente la mitad del diámetro significa nariz esférica (`from_shape`, `tools.rs:217`) | mm | v1 | ídem |
| `custom_attributes` | TEXT | Atributos libres reservados al llamador | — | — | **v2** | `put_geometry`, `write_tool` |
| `shank_diameter` | REAL | Diámetro del mango | `> 0` (`ShankNotPositive`); distinto de `diameter` a propósito | mm | **v3** | ídem |
| `overall_length` | REAL | Longitud total de la herramienta, mango incluido | `>= flute_length` | mm | **v3** | ídem |

## `tool_cutting_data` — 11 columnas

Los parámetros de corte de una herramienta en un material y una máquina. `id` se deriva de la
geometría en las dos rutas que escriben hoy: `<id>-cut` (`tool_of`, `tool_file.rs:188`;
`new_tool`, `tool_edit.rs:412`).

| Columna | Tipo | Significado | Valores válidos | Unidades | Migración | Escritor |
|---|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad del juego de datos de corte | libre; `<geometry_id>-cut` en lo que escribe la aplicación | — | v1 | `put_cutting_data`, `write_tool` |
| `rate_units` | INTEGER NOT NULL | Unidades en que se escribieron las velocidades | `0` = mm, `1` = pulgadas (`encode_units`); **no** reescala los valores guardados | — | v1 | ídem |
| `feed_rate` | REAL | Avance a lo largo del corte | `>= 0` (`FeedNegative`) | **mm/min** (el número que va al `F` del programa) | v1 | ídem |
| `plunge_rate` | REAL | Avance de penetración | `>= 0` (`PlungeNegative`) | mm/min | v1 | ídem |
| `spindle_speed` | INTEGER | Velocidad del husillo | `>= 1` (`SpindleNotPositive`) | rpm | v1 | ídem |
| `spindle_dir` | INTEGER | Sentido de giro | **siempre NULL**: ningún escritor lo rellena | — | v1 | nadie |
| `stepdown` | REAL | Profundidad de corte por pasada | `> 0` si está (`StepdownNotPositive`) | mm | v1 | `put_cutting_data`, `write_tool` |
| `stepover` | REAL | Paso lateral entre pasadas | `> 0` si está, y `<= diameter` (`StepoverWiderThanDiameter`) | mm | v1 | ídem |
| `clear_stepover` | REAL | Paso lateral al despejar | `> 0` si está; el modelo lo escribe como `None` al importar un archivo | mm | v1 | ídem |
| `tool_number` | INTEGER | Número con que el programa nombra la herramienta | `>= 1` (`NoToolNumber`, `ToolNumberNotPositive`); único en la práctica (`free_tool_number`, `src-tauri/src/lib.rs:1698`) | — | v1 | ídem |
| `notes` | TEXT | Notas libres | **siempre NULL** | — | v1 | nadie |

## `material` — 2 columnas y `machine` — 9 columnas

Existen para que el mismo cortador tenga datos de corte distintos por material y por máquina (el
argumento de normalización de `tools.rs:1-18`). Hoy ningún comando de la aplicación escribe en ellas;
las funciones `put_material` y `put_machine` (`tools.rs:893`, `:906`) son la única puerta.

| Columna | Tipo | Significado | Valores válidos | Unidades | Migración | Escritor |
|---|---|---|---|---|---|---|
| `material.id` | TEXT PK | Identidad del material | libre | — | v1 | `put_material` |
| `material.name` | TEXT NOT NULL | Nombre visible | no vacío en la práctica | — | v1 | `put_material` |
| `machine.id` | TEXT PK | Identidad de la máquina | libre | — | v1 | `put_machine` |
| `machine.name` | TEXT NOT NULL | Nombre visible | no vacío en la práctica | — | v1 | `put_machine` |
| `machine.make` | TEXT | Fabricante | — | — | v1 | `put_machine` |
| `machine.model` | TEXT | Modelo | — | — | v1 | `put_machine` |
| `machine.controller_type` | TEXT | Familia de controlador | — | — | v1 | `put_machine` |
| `machine.max_width` | REAL | Recorrido máximo en X | `> 0` | mm | v1 | `put_machine` |
| `machine.max_height` | REAL | Recorrido máximo en Y | `> 0` | mm | v1 | `put_machine` |
| `machine.support_rotary` | INTEGER | Soporta eje rotativo | **siempre `0`**: el `INSERT` lo fija y el conflicto no lo actualiza (`tools.rs:910-924`) | — | v1 | nadie |
| `machine.support_tool_change` | INTEGER | Soporta cambio de herramienta | **siempre `0`**, por lo mismo | — | v1 | nadie |

## `tool_entity` — 5 columnas

La tabla de unión: una fila por (herramienta, material, máquina). Es lo que hace que la biblioteca no
sea una lista plana.

| Columna | Tipo | Significado | Valores válidos | Migración | Escritor |
|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad de la unión | `<geometry_id>-link` (`link_id`, `tool_edit.rs:403`) | v1 | `write_tool` |
| `material_id` | TEXT | Material del contexto | NULL en lo que escribe este build | v1 | `write_tool` escribe NULL y **no** lo toca en el conflicto, para no borrar una asociación que su API no puede expresar (`tool_edit.rs:391-400`) |
| `machine_id` | TEXT | Máquina del contexto | NULL en lo que escribe este build | v1 | ídem |
| `tool_geometry_id` | TEXT NOT NULL | La herramienta | existe en `tool_geometry` | v1 | `write_tool` |
| `tool_cutting_data_id` | TEXT NOT NULL | Sus datos de corte | existe en `tool_cutting_data` | v1 | `write_tool` |

El índice `tool_entity_by_geometry` sobre `(tool_geometry_id, material_id, machine_id)` lo añade la
migración **v2** (`tools.rs:113`). La lectura ordena por `id` de esta tabla (`tools.rs:845`), así que el
orden de la biblioteca es el orden lexicográfico de `<geometry_id>-link`, no una columna de orden.

## `tool_tree_entry` — 7 columnas

El árbol de la biblioteca de la interfaz de referencia: grupos, orden entre hermanos y estado de
expansión.

| Columna | Tipo | Significado | Valores válidos | Migración | Escritor |
|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad del nodo | libre | v1 | **nadie** |
| `parent_group_id` | TEXT | Grupo padre; NULL es la raíz | id de otra fila | v1 | nadie |
| `sibling_order` | INTEGER NOT NULL | Orden entre hermanos | `>= 0` | v1 | nadie |
| `tool_geometry_id` | TEXT | La herramienta que cuelga del nodo | id existente o NULL para un grupo | v1 | nadie |
| `name` | TEXT | Nombre del grupo | — | v1 | nadie |
| `notes` | TEXT | Notas del grupo | — | v1 | nadie |
| `expanded` | INTEGER | Si el nodo está desplegado | `0`/`1` o NULL | v1 | nadie |

`tool_library_tree` **no** lee esta tabla: agrupa en memoria por `ToolKind` y cuenta
(`src-tauri/src/lib.rs:1475`). La tabla existe en el esquema y no tiene escritor en este build.

## `tool_name_format` — 3 columnas

| Columna | Tipo | Significado | Valores válidos | Migración | Escritor |
|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad del formato | libre | **v2** | **nadie** |
| `tool_type` | INTEGER NOT NULL | El tipo al que aplica | un `ToolKind::raw` | v2 | nadie |
| `format` | TEXT NOT NULL | La plantilla de nombre | texto | v2 | nadie |

## `migration` — 4 columnas

Creada por `migrate()`, no por una entrada de `MIGRATIONS` (`tools.rs:601-611`).

| Columna | Tipo | Significado | Valores válidos | Escritor |
|---|---|---|---|---|
| `version` | INTEGER NOT NULL | Versión de esquema aplicada | `1`…`3` | `migrate` |
| `subversion` | INTEGER NOT NULL | Sub-paso dentro de la versión; hoy siempre `0` | `0` | `migrate` |
| `name` | TEXT NOT NULL | Descripción corta de la migración | el `Migration::name` | `migrate` |
| `checksum` | TEXT NOT NULL | Digest FNV-1a de 64 bits del SQL, en hex | 16 caracteres hex (`checksum`, `tools.rs:1123`) | `migrate` |

Clave primaria: `(version, subversion)` (`tools.rs:607`). La versión almacenada es
`SELECT MAX(version) FROM migration` (`stored_version`, `tools.rs:587`), y un archivo que SQLite no
puede leer como biblioteca se rechaza nombrando el motivo (`StoreError::ToolLibrary`,
`cam-store/src/lib.rs:71`).

## El tipo de herramienta no siempre está en la columna

`ToolKind::of` lee `tool_type` cuando nombra un tipo conocido (`1`…`7`) y, cuando vale `0`, deduce la
forma de la geometría (`from_shape`, `tools.rs:217`): ángulo incluido → V-bit, radio de punta igual a
medio diámetro → nariz esférica, otro radio → radio de esquina, sin radio → fresa plana. Una fila
`0` es toda fila escrita por `cam-cli tools add` antes de que existiera el vocabulario, y por eso `0`
no puede significar ninguna herramienta real (`tools.rs:139-147`).

## El archivo de biblioteca (`tool_file.rs`)

Segundo formato, para exportar e importar: JSON con `format: "campilot-tool-library"` y `version: 1`,
una herramienta por objeto, cada longitud en milímetros con la unidad en el nombre del campo
(`diameter_mm`) y cada velocidad en mm/min (`tool_file.rs:1-16`). El tipo va como *slug* —`v-bit`,
`flat-end-mill`— y no como entero ni como etiqueta: la etiqueta es prosa y el entero es un detalle de
un esquema (`tool_file.rs:26-31`). Un *slug* desconocido se rechaza nombrándolo, y **todas** las
herramientas del archivo se validan antes de usar ninguna (`from_json`, `tool_file.rs:136-181`).

## Unidades

Las longitudes de la biblioteca están en milímetros y las velocidades en milímetros por minuto, sin
importar lo que digan `units` y `rate_units`: esas dos columnas recuerdan **en qué unidad se escribió**
el número para poder mostrarlo como se tecleó, no son una segunda escala (`ToolGeometry::units`,
`CuttingData::rate_units`, `tools.rs:273`, `:308`). La conversión de pulgadas solo pasa en el borde, con
`UnitSystem` y `cam_units::MM_PER_INCH = 25.4` (`cam-units/src/lib.rs:22`, `:70-90`).
