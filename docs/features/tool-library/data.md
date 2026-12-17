---
title: Feature — esquema de la biblioteca de herramientas
owner: TBD
sources:
  - src-tauri/crates/cam-store/src/tools.rs
  - src-tauri/crates/cam-store/src/tool_edit.rs
  - src-tauri/crates/cam-store/src/tool_file.rs
  - src-tauri/crates/cam-store/src/lib.rs
  - src-tauri/src/lib.rs
verified: 0c19419
status: current
---

# Esquema de la biblioteca de herramientas

Ocho tablas en `tools.sqlite`: siete de esquema funcional y una de control de migraciones. Todo lo de
esta página sale de `MIGRATIONS` (`src-tauri/crates/cam-store/src/tools.rs:39`) y de la tabla
`migration` que crea `ToolLibrary::migrate` (`tools.rs:690`).

Las migraciones son **solo hacia adelante** y se aplican en una transacción cada una, anotando versión,
nombre y un digest FNV-1a del SQL (`tools.rs:690-752`, `checksum` en `:1231`). La versión 1 siembra las
seis tablas funcionales; la 2 añade `custom_attributes` a `tool_geometry`, crea `tool_name_format` y un
índice; la 3 añade dos columnas de longitud a `tool_geometry`; la 4 añade la ventana de tolerancia
`tol_min`/`tol_max` y el `destination` a `tool_geometry` (`head_version() == 4`, `tools.rs:137`).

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
que la integridad la sostiene el código que escribe (`write_tool`, `tool_edit.rs:336`).

## Quién escribe, y con qué granularidad

La biblioteca tiene cinco escritores en `cam-store`; solo dos de ellos se usan desde los comandos del
host Tauri:

| Escritor | Qué escribe | Quién lo llama |
|---|---|---|
| `save_tool` (`tool_edit.rs:250`) | Una herramienta: valida, abre transacción y hace tres *upserts* | `tool_library_save`, `_create` y `_duplicate` (`src-tauri/src/lib.rs:2021`, `:2029`, `:2037`); también `cam-cli tools add` |
| `replace_tools` (`tool_edit.rs:310`) | La biblioteca entera: valida **todas** las herramientas antes de borrar nada y escribe todas en una transacción | `tool_library_import`, en los dos modos (`src-tauri/src/lib.rs:2052`) |
| `remove_tool` (`tool_edit.rs:313`) | Una herramienta y sus datos de corte | solo los tests del store (`cam-store/tests/tool_edit.rs:195`); **ningún comando Tauri** (`invoke_handler`, `src-tauri/src/lib.rs:3549`) |
| `put_geometry`, `put_cutting_data` (`tools.rs:665`, `:734`) | Una fila suelta, sin validar y sin transacción | solo los tests del host y del store |
| `put_material`, `put_machine` (`tools.rs:893`, `:906`) | Una fila de `material` o `machine` | solo los tests del store: no hay comando |

`save_tool` es la puerta del host porque valida él mismo: la regla de
[`validate_tool`](data.md#reglas-de-la-herramienta-final) no se puede saltar por no pedirla.

## `tool_geometry` — 17 columnas

La geometría de la herramienta. Es la tabla que nombra la identidad: `id` es lo que un `Toolpath`
guarda en `tool_id`.

| Columna | Tipo | Significado | Valores válidos | Unidades | Migración | Escritor |
|---|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad estable de la geometría | libre; `tool-<n>` en lo que crea la aplicación (`fresh_tool_id`, `src-tauri/src/lib.rs:2880`) | — | v1 | `put_geometry`, `write_tool` |
| `name_format` | TEXT NOT NULL | Plantilla del nombre visible; guarda tanto una plantilla como un nombre plano | texto arbitrario; la forma la decide `rendered_name` (`tool_edit.rs:936`) | — | v1 | ídem |
| `notes` | TEXT | Notas libres | **siempre NULL**: `write_tool` inserta el literal `NULL` y ninguna actualización lo toca (`tool_edit.rs:346`) | — | v1 | nadie |
| `tool_type` | INTEGER NOT NULL | El tipo de herramienta, como código | `1`…`7` = `ToolKind::raw`; `0` = `LEGACY_RAW`, «quien escribió no lo dijo» (`tools.rs:170`, `:184`) | — | v1 | `put_geometry`, `write_tool`, `apply_kind_change` (`tool_edit.rs:852`) |
| `units` | INTEGER NOT NULL | Unidades en que se escribió la geometría | `0` = mm, `1` = pulgadas (`encode_units`, `tools.rs:1133`); las longitudes guardadas son **siempre** milímetros | — | v1 | ídem |
| `diameter` | REAL | Diámetro de corte | `> 0` y finito (`ToolProblem::NoDiameter`, `DiameterNotPositive`) | mm | v1 | ídem |
| `included_angle` | REAL | Ángulo incluido de una punta | si está, `> 0` y `< 180` (`AngleOutOfRange`); **obligatorio** para `v-bit` y `drill` | ° | v1 | ídem |
| `flat_diameter` | REAL | Ancho del plano en la punta de un cono | si está, sin regla propia en `validate_tool`; para `v-bit`, `> 0` y `< diameter` | mm | v1 | ídem |
| `num_flutes` | INTEGER | Número de filos | siempre presente y `>= 1` (`NoFlutes`, `FlutesNotPositive`) | — | v1 | ídem |
| `flute_length` | REAL | Longitud útil de filo | sin regla de signo; cuando hay `overall_length`, no puede excederlo (`OverallShorterThanFlute`) | mm | v1 | ídem |
| `tip_radius` | REAL | Radio de punta de una fresa de nariz esférica o de radio de esquina | si está, sin regla general; para `ball-nose`, exactamente la mitad del diámetro; para `corner-radius`, `> 0` y `<= diameter / 2` | mm | v1 | ídem |
| `custom_attributes` | TEXT | Atributos libres reservados al llamador | — | — | **v2** | `put_geometry`, `write_tool` |
| `shank_diameter` | REAL | Diámetro del mango | si está, `> 0` y finito (`ShankNotPositive`); distinto de `diameter` a propósito | mm | **v3** | ídem |
| `overall_length` | REAL | Longitud total de la herramienta, mango incluido | `>= flute_length` cuando ambos existen | mm | **v3** | ídem |
| `tol_min` | REAL | Límite inferior de la ventana de tolerancia del diámetro (O22) | si está, finito y `>= 0` (`TolMinNegative`); nunca mayor que `tol_max` (`TolWindowInverted`) | mm | **v4** | ídem |
| `tol_max` | REAL | Límite superior de la ventana de tolerancia del diámetro (O22) | si está, finito y `>= 0` (`TolMaxNegative`) | mm | **v4** | ídem |
| `destination` | TEXT | Destino de la herramienta, como el *slug* de `ToolDestination` (O22) | si está, un slug que este build conoce: `isolation`, `non-copper-clear`, `cutout`, `paint`, `drilling`, `panelize`; **ausente es «sin destino»**, nunca un valor por defecto | — | **v4** | ídem |

## `tool_cutting_data` — 11 columnas

Los parámetros de corte de una herramienta en un material y una máquina. `id` se deriva de la
geometría en las rutas que escriben hoy: `<id>-cut` (`new_tool`, `tool_edit.rs:425`; `tool_of`,
`tool_file.rs:206`; `duplicate_tool`, `tool_edit.rs:925`).

| Columna | Tipo | Significado | Valores válidos | Unidades | Migración | Escritor |
|---|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad del juego de datos de corte | libre; `<geometry_id>-cut` en lo que escribe la aplicación | — | v1 | `put_cutting_data`, `write_tool` |
| `rate_units` | INTEGER NOT NULL | Unidades en que se escribieron las velocidades | `0` = mm, `1` = pulgadas (`encode_units`); **no** reescala los valores guardados | — | v1 | ídem |
| `feed_rate` | REAL | Avance a lo largo del corte | si está, `>= 0` y finito (`FeedNegative`) | **mm/min** (el número que va al `F` del programa) | v1 | ídem |
| `plunge_rate` | REAL | Avance de penetración | si está, `>= 0` y finito (`PlungeNegative`) | mm/min | v1 | ídem |
| `spindle_speed` | INTEGER | Velocidad del husillo | `>= 1` si está (`SpindleNotPositive`) | rpm | v1 | ídem |
| `spindle_dir` | INTEGER | Sentido de giro | **siempre NULL**: `write_tool` inserta el literal `NULL` y no está en el `DO UPDATE` (`tool_edit.rs:374`) | — | v1 | nadie |
| `stepdown` | REAL | Profundidad de corte por pasada | si está, `> 0` y finito (`StepdownNotPositive`) | mm | v1 | `put_cutting_data`, `write_tool` |
| `stepover` | REAL | Paso lateral entre pasadas | si está, `> 0` y `<= diameter` (`StepoverNotPositive`, `StepoverWiderThanDiameter`) | mm | v1 | ídem |
| `clear_stepover` | REAL | Paso lateral al despejar | si está, sin regla en `validate_tool`; `new_tool` y `from_json` lo dejan en `None` | mm | v1 | ídem |
| `tool_number` | INTEGER | Número con que el programa nombra la herramienta | obligatorio y `>= 1` (`NoToolNumber`, `ToolNumberNotPositive`); único en la práctica (`free_tool_number`, `src-tauri/src/lib.rs:2897`; `next_tool_number`, `tool_edit.rs:962`) | — | v1 | ídem |
| `notes` | TEXT | Notas libres | `write_tool` la escribe desde `CuttingData::notes`; `new_tool` y `from_json` la dejan en `None` | — | v1 | `write_tool` |

## `material` — 2 columnas y `machine` — 9 columnas

Existen para que el mismo cortador tenga datos de corte distintos por material y por máquina (el
argumento de normalización de `tools.rs:1-16`). Hoy ningún comando de la aplicación escribe en ellas;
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
| `machine.support_rotary` | INTEGER | Soporta eje rotativo | **siempre `0`**: el `INSERT` lo fija y el conflicto no lo actualiza (`tools.rs:910-917`) | — | v1 | nadie |
| `machine.support_tool_change` | INTEGER | Soporta cambio de herramienta | **siempre `0`**, por lo mismo | — | v1 | nadie |

## `tool_entity` — 5 columnas

La tabla de unión: una fila por (herramienta, material, máquina). Es lo que hace que la biblioteca no
sea una lista plana.

| Columna | Tipo | Significado | Valores válidos | Migración | Escritor |
|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad de la unión | `<geometry_id>-link` (`link_id`, `tool_edit.rs:412`) | v1 | `write_tool` |
| `material_id` | TEXT | Material del contexto | NULL en lo que escribe este build | v1 | `write_tool` escribe NULL y **no** lo toca en el conflicto, para no borrar una asociación que su API no puede expresar (`tool_edit.rs:394-406`) |
| `machine_id` | TEXT | Máquina del contexto | NULL en lo que escribe este build | v1 | ídem |
| `tool_geometry_id` | TEXT NOT NULL | La herramienta | existe en `tool_geometry` | v1 | `write_tool` |
| `tool_cutting_data_id` | TEXT NOT NULL | Sus datos de corte | existe en `tool_cutting_data` | v1 | `write_tool` |

El índice `tool_entity_by_geometry` sobre `(tool_geometry_id, material_id, machine_id)` lo añade la
migración **v2** (`tools.rs:113`). La lectura ordena por `id` de esta tabla (`tools.rs:845`), así que el
orden de la biblioteca es el orden lexicográfico de `<geometry_id>-link`, no una columna de orden. Ese
orden es también el que publica el árbol y el que agrupa las filas por tipo: los grupos aparecen en el
orden en que la primera herramienta de cada tipo aparece en la lectura (`tool_tree_impl`,
`src-tauri/src/lib.rs:1554`).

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
(`src-tauri/src/lib.rs:1554`). La tabla existe en el esquema y no tiene escritor en este build.

## `tool_name_format` — 3 columnas

| Columna | Tipo | Significado | Valores válidos | Migración | Escritor |
|---|---|---|---|---|---|
| `id` | TEXT PK | Identidad del formato | libre | **v2** | **nadie** |
| `tool_type` | INTEGER NOT NULL | El tipo al que aplica | un `ToolKind::raw` | v2 | nadie |
| `format` | TEXT NOT NULL | La plantilla de nombre | texto | v2 | nadie |

## `migration` — 4 columnas

Creada por `migrate()`, no por una entrada de `MIGRATIONS` (`tools.rs:603-611`).

| Columna | Tipo | Significado | Valores válidos | Escritor |
|---|---|---|---|---|
| `version` | INTEGER NOT NULL | Versión de esquema aplicada | `1`…`4` | `migrate` |
| `subversion` | INTEGER NOT NULL | Sub-paso dentro de la versión; hoy siempre `0` | `0` | `migrate` |
| `name` | TEXT NOT NULL | Descripción corta de la migración | el `Migration::name` | `migrate` |
| `checksum` | TEXT NOT NULL | Digest FNV-1a de 64 bits del SQL, en hex | 16 caracteres hex (`checksum`, `tools.rs:1123`) | `migrate` |

Clave primaria: `(version, subversion)` (`tools.rs:700`). La versión almacenada es
`SELECT MAX(version) FROM migration` (`stored_version`, `tools.rs:679`), y un archivo que SQLite no
puede leer como biblioteca se rechaza nombrando el motivo (`StoreError::ToolLibrary`,
`cam-store/src/lib.rs:69`).

## El tipo de herramienta no siempre está en la columna

`ToolKind::of` lee `tool_type` cuando nombra un tipo conocido (`1`…`7`) y, cuando vale `0`, deduce la
forma de la geometría (`from_shape`, `tools.rs:226`): ángulo incluido → V-bit, radio de punta igual a
medio diámetro → nariz esférica, otro radio → radio de esquina, sin radio → fresa plana. Una fila
`0` es toda fila escrita por `cam-cli tools add` antes de que existiera el vocabulario, y por eso `0`
no puede significar ninguna herramienta real (`tools.rs:153-155`).

`from_shape` no puede probar `drill`, `engraving` ni `isolation-mill`: un taladro y una V comparten el
ángulo incluido, y una fresa plana de grabado o de aislamiento se lee igual que una fresa plana. Esos
tres tipos solo son alcanzables por un código guardado (`from_shape`, `tools.rs:219-226`).

## Reglas de la herramienta final

Hay dos capas, y las dos corren en un guardado:

- `validate_tool` (`tool_edit.rs:157`) es la regla general de todo lo que entra a la biblioteca, y
  `save_tool` la ejecuta él mismo antes de abrir la transacción. Devuelve el primer problema en el
  orden en que el formulario se lee: diámetro, filos, caña, ángulo, longitudes, pasadas, avances,
  husillo y número.
- `check_kind_invariants` (`tool_edit.rs:783`) es la regla que **depende del tipo** y se verifica sobre
  la herramienta final, después de aplicar el tipo y de superponer la geometría explícita. Para
  `ball-nose` exige radio `= diameter / 2`; para `v-bit` y `drill`, ángulo incluido en `(0°, 180°)`;
  para `v-bit`, plano `> 0` y `< diameter`; para `corner-radius`, radio `> 0` y `<= diameter / 2`.

`apply_kind_change` (`tool_edit.rs:852`) es el único sitio que decide qué valores derivados cambia un
cambio de tipo: el radio de una `ball-nose` se deriva del diámetro; el ángulo incluido se re-siembra
desde el catálogo de fábrica (`factory_tools`, `tool_edit.rs:454`) **solo** cuando el tipo cambia de
verdad o el ángulo falta; el plano de una `v-bit` y el radio de una `corner-radius` se rellenan solo si
faltan. Ningún otro campo de geometría, ningún avance y ningún *stepover* se tocan. Un cambio de tipo
que no puede cumplir sus invariantes devuelve `MissingKindDefault` o `IncompatibleKindDefault` y deja la
herramienta como estaba.

## El archivo de biblioteca (`tool_file.rs`)

Segundo formato, para exportar e importar: JSON con `format: "campilot-tool-library"` y `version: 1`
(`FORMAT`, `tool_file.rs:26`; `VERSION`, `:29`), una herramienta por objeto, cada longitud en
milímetros con la unidad en el nombre del campo (`diameter_mm`, `shank_diameter_mm`,
`overall_length_mm`) y cada velocidad en mm/min (`feed_mm_per_min`, `plunge_mm_per_min`). El tipo va
como *slug* —`v-bit`, `flat-end-mill`— y no como entero ni como etiqueta: la etiqueta es prosa y el
entero es un detalle de un esquema (`tool_file.rs:10-17`). Un *slug* desconocido se rechaza nombrándolo
(`ToolFileError::UnknownKind`), y **todas** las herramientas del archivo se validan antes de usar
ninguna (`from_json`, `tool_file.rs:136`).

El archivo no guarda `notes`, `custom_attributes`, `spindle_dir` ni `clear_stepover`: al importar, esos
campos quedan en `None` (`tool_of`, `tool_file.rs:188`). La escritura es `to_json` (`tool_file.rs:122`),
que devuelve `Result` porque serializar puede fallar.

## Unidades

Las longitudes de la biblioteca están en milímetros y las velocidades en milímetros por minuto, sin
importar lo que digan `units` y `rate_units`: esas dos columnas recuerdan **en qué unidad se escribió**
el número para poder mostrarlo como se tecleó, no son una segunda escala (`ToolGeometry::units`,
`CuttingData::rate_units`, `tools.rs:282`, `:315`). La conversión de pulgadas solo pasa en el borde, con
`UnitSystem` y `cam_units::MM_PER_INCH = 25.4` (`cam-units/src/lib.rs:23`, `:70-90`).

## Open questions

- Owner de este documento: `TBD (owner: TBD)`.
- El formato de archivo declara `version: 1` y esta build no lee otra; no hay fuente que diga qué
  política de compatibilidad se seguirá al cambiarlo: `TBD (owner: TBD)`.
