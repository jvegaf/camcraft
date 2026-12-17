---
title: Referencia de la CLI cam-cli
owner: TBD
sources:
  - src-tauri/crates/cam-cli/src/**
  - src-tauri/crates/cam-cli/Cargo.toml
verified: 730f398
status: current
---

# Referencia de la CLI `cam-cli`

> **Documento mantenido a mano.** No lo genera ninguna herramienta: la CLI no publica OpenAPI,
> AsyncAPI ni un esquema de argumentos. Su fuente real es el despacho de
> `src-tauri/crates/cam-cli/src/lib.rs` (`run`, líneas 240-268), el texto de `--help`
> (líneas 57-156) y el parseo de flags de cada módulo en `commands/`, `pieces.rs`,
> `printsheet.rs` y `script.rs`. Si el despacho cambia y este documento no, está obsoleto.

## Contrato de flujo

- **stdout**: el resultado de máquina del comando — el reporte, el listado, el documento, el CSV,
  el HTML o el programa G-code (por ejemplo `src-tauri/crates/cam-cli/src/commands/validate.rs:8`).
- **stderr**: diagnóstico humano — la línea `error: …` del binario
  (`src-tauri/crates/cam-cli/src/main.rs:12`), la línea `wrote …` de una escritura
  (`src-tauri/crates/cam-cli/src/commands/import.rs:69-74`), y el reporte de un comando que además
  emite un programa, para no mezclarlo con el G-code
  (`src-tauri/crates/cam-cli/src/commands/cutout.rs:379`, `:203-227`).
- Un reporte nunca se imprime con `print!` directo cuando puede fallar la escritura: pasa por
  `write_report`, que convierte un sink que rechaza bytes en un `Failure` en vez de un panic
  (`src-tauri/crates/cam-cli/src/lib.rs:234-241`).

## Árbol de despacho

```mermaid
flowchart TD
    A["cam-cli &lt;command&gt; [options]"] --> B{"primer argumento"}
    B -- "ninguno" --> H["HELP a stdout + exit 2"]
    B -- "--help / -h / help" --> G["HELP a stdout + exit 0"]
    B -- "validate" --> V["commands::validate::run"]
    B -- "inspect" --> I["commands::inspect::run"]
    B -- "import" --> M["commands::import::run"]
    B -- "export" --> E["commands::export::run"]
    B -- "check" --> C["commands::check::run"]
    B -- "drill" --> D["commands::drill::run"]
    B -- "cutout" --> CO["commands::cutout::run"]
    B -- "program" --> P["commands::cutout::program"]
    B -- "isolate" --> IS["commands::isolate::run"]
    B -- "ncc" --> NC["commands::ncc::run"]
    B -- "parts" --> PA["pieces::parts_command"]
    B -- "cutlist" --> CL["pieces::cutlist_command"]
    B -- "report" --> R["printsheet::report_command"]
    B -- "tools" --> T["commands::tools::run"]
    B -- "postp" --> PP["commands::postp::run"]
    B -- "script" --> S["script::script_command"]
    B -- "otro" --> X["Failure::input: unknown command + exit 2"]
```

Despacho: `src-tauri/crates/cam-cli/src/lib.rs:240-268`. El binario traduce el resultado a un
código de proceso y escribe `error: {mensaje}` en stderr cuando hay fallo
(`src-tauri/crates/cam-cli/src/main.rs:8-16`).

## Códigos de salida

| Código | Significado | Fuente |
|---|---|---|
| `0` | Éxito | `src-tauri/crates/cam-cli/src/main.rs:10` |
| `2` | Entrada inválida, opción desconocida o documento que el comando no puede leer (`Failure::input`) | `src-tauri/crates/cam-cli/src/lib.rs:185-189` |
| `3` | Esquema de documento no soportado (`Failure::schema`, usado por `classify_invalid` cuando el mensaje del store dice `unsupported document schema`) | `src-tauri/crates/cam-cli/src/lib.rs:183-187`, `:300-308` |
| `4` | Error del post-procesador: `.pp` ilegible o inválido, o emisión que el dialecto no puede expresar (`Failure::post`) | `src-tauri/crates/cam-cli/src/lib.rs:199-203` |
| `5` | `check` encontró problemas de vectores (`Failure::vectors`) | `src-tauri/crates/cam-cli/src/lib.rs:206-210`, `src-tauri/crates/cam-cli/src/commands/check.rs:58-61` |
| `7` | Documentado en el doc de módulo como «una anidación que no pudo colocar cada instancia», pero **ningún constructor de `Failure` lo produce hoy** y el texto de `--help` no lo lista | `src-tauri/crates/cam-cli/src/lib.rs:9` (promesa) frente a `:150-155` (texto real) |

Un script propaga el código de su subcomando y reescribe el mensaje como
`line {line}:{column}: {message}` (`Failure::at`, `src-tauri/crates/cam-cli/src/lib.rs:210-217`).
Cualquier código no listado aquí no existe en el binario: `main` convierte `Failure::code` sin
traducirlo (`src-tauri/crates/cam-cli/src/main.rs:13`).

## Subcomandos

### `validate <document>`

Lee el documento (valida al leer) y escribe a stdout una línea:
`valid: N layer(s), N entity(ies), N toolpath(s)` (`src-tauri/crates/cam-cli/src/commands/validate.rs:5-22`).
Sin flags. Un documento inválido o de esquema desconocido sale con `2` o `3`.

### `inspect <document>`

Lee el documento y escribe a stdout schema, job, capas, toolpaths y longitud total de geometría
(`src-tauri/crates/cam-cli/src/commands/inspect.rs:3-32`). Sin flags.

### `import <input>`

Importa DXF o SVG a un documento nuevo (`src-tauri/crates/cam-cli/src/commands/import.rs:8-76`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--out <path>` | ruta | ninguno | Escribe el documento ahí; sin él se imprime solo el reporte |
| `--layer <name>` | texto | ninguno | Mete todo contorno importado en una capa con ese nombre |
| `--role <role>` | enumerado `copper_top`, `copper_bottom`, `mask`, `silk`, `outline`, `drill`, `keepout` (acepta también la forma con guion) | ninguno | Rol de las capas importadas |
| `--side <side>` | enumerado `top`, `bottom`, `both` | ninguno | Lado de las capas importadas |
| `--tolerance <mm>` | número | `0.01` (texto de ayuda; `ImportOptions::default()`) | Tolerancia de aplanado de curvas; debe ser positiva |

Con `--out` escribe el archivo y manda `wrote N layer(s), N entity(ies) to <path>` a stderr; el
reporte de la importación va siempre a stdout (`src-tauri/crates/cam-cli/src/commands/import.rs:65-76`).

### `export <document>`

Escribe la geometría del documento en cualquiera de los cuatro formatos que el crate sabe escribir: DXF,
SVG, Gerber o Excellon (`src-tauri/crates/cam-cli/src/commands/export.rs:15-87`, y las cuatro variantes en
`src-tauri/crates/cam-export/src/lib.rs:28-37`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--format <name>` | `dxf`, `svg`, `gerber` o `excellon` (sin distinguir mayúsculas) | obligatorio | Formato de salida, resuelto por `Format::from_name` (`src-tauri/crates/cam-export/src/lib.rs:72-78`); un nombre desconocido se rechaza en vez de deducirse de la extensión |
| `--out <path>` | ruta | stdout | Destino; no puede ser el mismo documento que se lee |

Sin `--out` los bytes van a stdout. Con `--out` la escritura es atómica y se anuncia
`wrote <path> (N bytes)` por stderr (`src-tauri/crates/cam-cli/src/commands/export.rs:55-87`).

**Deriva conocida, del lado del código.** El texto de `--help` y los dos mensajes de error del comando
siguen anunciando dos formatos —«dxf or svg»— (`src-tauri/crates/cam-cli/src/lib.rs:72-73`,
`src-tauri/crates/cam-cli/src/commands/export.rs:27`, `:50`), mientras el parser resuelve los cuatro
nombres y los cuatro llegan a un escritor (`src-tauri/crates/cam-export/src/lib.rs:113-120`). Esta tabla
documenta lo que el código hace; la cadena desfasada es una corrección pendiente **en el código**, no en
esta página.

### `check <document>`

Reporta contornos abiertos, autointersecciones y segmentos degenerados, ordenados por id y luego por
orden del hallazgo (`src-tauri/crates/cam-cli/src/commands/check.rs:3-61`). Sin flags. Si todo está
bien imprime `all vectors valid` y sale con `0`; si hay hallazgos los imprime a stdout y falla con
código `5`.

### `drill <excellon>`

Perfora desde una tabla Excellon: agrupa por herramienta, ordena de forma determinista y emite
G-code (`src-tauri/crates/cam-cli/src/commands/drill.rs:45-186`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--post <file>` | ruta | obligatorio | Post-procesador `.pp` |
| `--cut-depth <mm>` | número | obligatorio | Profundidad total bajo la superficie |
| `--peck-depth <mm>` | número | `0` (un solo plunge) | Profundidad de peck |
| `--start-depth <mm>` | número | `0` | Profundidad a la que empieza el corte |
| `--retract <mode>` | `full` o un número de mm | `full` | Retracción sobre cada peck |
| `--slot-mode <mode>` | `drill` o `trajectory` | `drill` | Tratamiento de ranuras |
| `--job <document>` | ruta | ninguno | Documento cuyo board/origen mapea coordenadas |
| `--out <path>` | ruta | stdout | Escribe el G-code al archivo |

El reporte va a stderr y el programa a stdout o al archivo, con `wrote <path> (N bytes)` en stderr
(`src-tauri/crates/cam-cli/src/commands/drill.rs:166-183`). Un `.pp` inválido sale con `4`; un Excellon ilegible, con `2`.

### `cutout <document>`

Recorta el board del stock siguiendo sus toolpaths de cutout, con las pestañas que el documento
pida (`src-tauri/crates/cam-cli/src/commands/cutout.rs:179-247`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--diameter <mm>` | número | obligatorio, > 0 | Diámetro de la herramienta que corta |
| `--post <file>` | ruta | ninguno | Sin él solo se imprime el reporte y `--out` se rechaza |
| `--out <path>` | ruta | stdout | Escribe el G-code al archivo |
| `--tool <number>` | entero | `1` | Número de herramienta de los segmentos emitidos |
| `--feed <mm/min>` | número | `100` | Avance de corte |
| `--plunge <mm/min>` | número | `30` | Avance de plunge |
| `--spindle <rpm>` | entero | `18000` | Velocidad de husillo |

Sin `--post`, el reporte va a stdout. Con `--post`, el reporte va a stderr y el programa a stdout o
al archivo (`src-tauri/crates/cam-cli/src/commands/cutout.rs:207-228`, `src-tauri/crates/cam-cli/src/commands/cutout.rs:350-382`).

### `isolate <document>`

Rutea aislamiento para los toolpaths `Isolation`: une el cobre, calcula pasadas por
`iso_type`/`keep_pours`, protege contra gouge y emite (`src-tauri/crates/cam-cli/src/commands/isolate.rs:108-170`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--diameter <mm>` | número | obligatorio, > 0 | Diámetro o ancho efectivo de la herramienta |
| `--post <file>` | ruta | ninguno | Sin él solo se imprime el reporte |
| `--out <path>` | ruta | stdout | Escribe el G-code al archivo |
| `--tool <number>` | entero | `1` | Número de herramienta |
| `--feed <mm/min>` | número | `100` | Avance de corte |
| `--plunge <mm/min>` | número | `30` | Avance de plunge |
| `--spindle <rpm>` | entero | `18000` | Velocidad de husillo |
| `--vbit-angle <deg>` | número | ninguno | Ángulo incluido de V-bit para derivar la profundidad (junto con `--vbit-tip`) |
| `--vbit-tip <mm>` | número | ninguno | Diámetro plano de la punta del V-bit (junto con `--vbit-angle`) |

Mismo reparto de flujos que `cutout`: reporte a stdout sin `--post`, reporte a stderr con `--post`
(`src-tauri/crates/cam-cli/src/commands/isolate.rs:126-146`, `src-tauri/crates/cam-cli/src/commands/isolate.rs:265-292`).

### `ncc <document>`

Despeje de no-cobre para los toolpaths `NonCopperClear`: envolvente desde cobre y contorno, relleno
por método (`standard`/`seed`/`lines`) y emisión
(`src-tauri/crates/cam-cli/src/commands/ncc.rs:103-165`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--diameter <mm>` | número | obligatorio, > 0 | Diámetro de la herramienta |
| `--post <file>` | ruta | ninguno | Sin él solo se imprime el reporte |
| `--out <path>` | ruta | stdout | Escribe el G-code al archivo |
| `--tool <number>` | entero | `1` | Número de herramienta |
| `--feed <mm/min>` | número | `100` | Avance de corte |
| `--plunge <mm/min>` | número | `30` | Avance de plunge |
| `--spindle <rpm>` | entero | `18000` | Velocidad de husillo |

Mismo reparto de flujos que `cutout` (`src-tauri/crates/cam-cli/src/commands/ncc.rs:121-141`, `src-tauri/crates/cam-cli/src/commands/ncc.rs:220-240`).

### `program <document>`

Programa completo del board: primero la perforación Excellon y después el cutout, con un solo
`Job` para que taladros y contorno caigan en el mismo board
(`src-tauri/crates/cam-cli/src/commands/cutout.rs:254-382`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--drill <file.drl>` | ruta | obligatorio | Tabla Excellon |
| `--post <file>` | ruta | obligatorio | Post-procesador `.pp` |
| `--cut-depth <mm>` | número | obligatorio | Profundidad de perforación bajo la superficie |
| `--diameter <mm>` | número | obligatorio | Diámetro de la herramienta que recorta el board |
| `--peck-depth <mm>` | número | `0` | Profundidad de peck |
| `--start-depth <mm>` | número | `0` | Profundidad a la que empieza la perforación |
| `--retract <mode>` | `full` o número de mm | `full` | Retracción sobre cada peck |
| `--slot-mode <mode>` | `drill` o `trajectory` | `drill` | Tratamiento de ranuras |
| `--out <path>` | ruta | stdout | Escribe el G-code al archivo |
| `--tool <number>` | entero | `1` | Número de herramienta de los segmentos de cutout |
| `--feed <mm/min>` | número | `100` | Avance de corte |
| `--plunge <mm/min>` | número | `30` | Avance de plunge |
| `--spindle <rpm>` | entero | `18000` | Velocidad de husillo |

La parametría de nivel programa no es de flags: el programa sale con el setup que el documento
declara — `safe_z`, `dwell` (`G4` de arranque), aparcamiento `end_xy`/`end_z`, sentido de husillo
y `optimize_order` — (`src-tauri/crates/cam-cli/src/commands/cutout.rs:609-619`, `:234`, `:340-342`).

El reporte (hits, herramientas, cambios de herramienta, movimientos) va a stderr; el programa a
stdout o al archivo (`src-tauri/crates/cam-cli/src/commands/cutout.rs:350-380`).

### `parts <document>`

Autoriza piezas de anidación: una por fila de una lista de cuatro columnas
(`src-tauri/crates/cam-cli/src/pieces.rs:59-128`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--csv <file>` | ruta | obligatorio | Lista de piezas; se lee con `cam_import::csv::import` |
| `--layer <name>` | texto | capa nueva con id `fresh_layer_id` | Capa destino de los contornos creados |
| `--out <path>` | ruta | el mismo documento leído | Escribe el documento ahí |

Escribe siempre el documento (al `--out` o sobre el original) y manda `wrote N layer(s), N
entity(ies) to <path>` a stderr; el reporte de lo leído va a stdout (`:90-106`). El `--help`
menciona además `--entity/--instances/--id/--name`, pero el parser solo acepta `--csv`, `--layer` y
`--out` (`src-tauri/crates/cam-cli/src/pieces.rs:59-87`).

### `cutlist <document>`

Reporta las colocaciones de la anidación como cut list CSV: cabecera
`part,sheet,x,y,rotation,width,height` y una fila por instancia colocada, en mm
(`src-tauri/crates/cam-cli/src/pieces.rs:44-45`, `:315-345`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--out <path>` | ruta | stdout | Escribe el CSV al archivo |

Un documento sin anidación guardada se rechaza con código `2` (`src-tauri/crates/cam-cli/src/pieces.rs:350-372`).

### `report <document>`

Escribe una hoja de impresión HTML autocontenida de la anidación: una tarjeta por sheet, cada
colocación dibujada, la utilización que el documento guarda, y una sección `Omitted` con lo que no
puede mostrar (`src-tauri/crates/cam-cli/src/printsheet.rs:1-30`, `:76-95`).

| Flag | Tipo | Defecto | Efecto |
|---|---|---|---|
| `--out <path>` | ruta | stdout | Escribe el HTML al archivo |

Rechaza con `2` un documento sin anidación (`src-tauri/crates/cam-cli/src/printsheet.rs:374-390`).

### `tools list <library>` y `tools add <library>`

`tools list` lee la biblioteca SQLite e imprime una línea por herramienta:
`T<n> <nombre> diameter <mm>` (`src-tauri/crates/cam-cli/src/commands/tools.rs:7-34`).

`tools add` abre la biblioteca, construye un `StoredTool` y lo guarda; imprime
`added <id> as T<n> with a <d> mm diameter` (con el slug del tipo si se dio `--kind`)
(`src-tauri/crates/cam-cli/src/commands/tools.rs:35-250`).

| Flag | Tipo | Defecto |
|---|---|---|
| `--id <id>` | texto | obligatorio |
| `--diameter <mm>` | número | obligatorio |
| `--number <n>` | entero | obligatorio |
| `--name-format <fmt>` | texto | `{Tool Type} ({Diameter|F}{Units Short})` |
| `--kind <slug>` | slug de `ToolKind` | `flat-end-mill` |
| `--flutes <n>` | entero | `2` |
| `--included-angle`, `--flat-diameter`, `--tip-radius`, `--flute-length`, `--shank-diameter`, `--overall-length` | número / `Length` | ninguno |
| `--feed <mm/min>` | número | `100` |
| `--plunge <mm/min>` | número | `30` |
| `--spindle <rpm>` | entero | `18000` |
| `--stepdown <mm>` | número | `6` |
| `--stepover <mm>` | número | ninguno |

### `postp validate <file>`

Parsea un `.pp` y reporta lo que declara: `post`, `extension`, `units`, `variables`, `blocks`, a
stdout (`src-tauri/crates/cam-cli/src/commands/postp.rs:5-25`). Un archivo ilegible es código `2` y
un dialecto inválido es código `4`.

### `script [--param NAME=VALUE ...] <file.cam>`

Ejecuta un lenguaje de comandos línea a línea contra el documento que el propio script abre
(`src-tauri/crates/cam-cli/src/script.rs:73-170`). No toma `--out`: solo el script escribe, con
`save`. Los comandos son `open <document>`, `sheet <width> <height>`, `part <instances>
<entity>[,<entity>…]`, `validate`, `save <document>`, `parts --csv <file> [--layer <name>]`,
`cutlist [--out <path>]`, `import <input> [--layer <name>] [--role <role>] [--side <side>]
[--tolerance <mm>]`, `isolate [--diameter <mm>] [--post <file>] [--out <path>] …` y
`export --format <name> [--out <path>]` (`src-tauri/crates/cam-cli/src/script.rs:73-170`).
`import`, `isolate` y `export` trabajan sobre el documento abierto: no aceptan una ruta de
documento propia, y `import` tampoco `--out` (el documento se escribe con `save`).

Dos extensiones mantienen la forma de DSL de comandos, sin convertirlo en un lenguaje de
programación:

- **Parámetros `$NAME`.** `--param NAME=VALUE` es repetible y cada nombre se declara una vez; el
  valor se sustituye en las posiciones de argumento (nunca en la palabra del comando). Una
  referencia a un parámetro no provisto falla con código 2 nombrando el parámetro, y un `$NAME`
  malformado también se rechaza (`src-tauri/crates/cam-cli/src/script.rs:157-215`,
  `:642-690`).
- **`repeat <file>` … `end`.** El bloque corre una vez por fila del archivo, que es CSV con fila de
  cabecera: cada columna queda disponible como `$COLUMN` (la fila más interna gana sobre las
  externas y sobre `--param`). El dialecto son campos separados por coma, recortados, sin comillas,
  con líneas en blanco y comentarios `#` ignorados; la cabecera es obligatoria y cada fila debe
  traer exactamente tantos campos como ella. Cada iteración reporta `iteration N of M (row R)`, los
  bloques anidan, y un `repeat` sin `end` o un `end` sin `repeat` se rechazan en su propia línea
  (`src-tauri/crates/cam-cli/src/script.rs:414-640`).

Los reportes van a stdout y los avisos (la línea de `save`) a stderr (`src-tauri/crates/cam-cli/src/script.rs:270-320`). Un rechazo nombra
línea y columna: `line {line}:{column}: {message}`, conservando el código del subcomando
equivalente (`src-tauri/crates/cam-cli/src/script.rs:20-28`, `src-tauri/crates/cam-cli/src/lib.rs:210-217`).

## Flujo headless de trabajo

El recorrido que un usuario corre de punta a punta: validar, importar, aislar/despejar/recortar,
programar y exportar. `program` recalcula perforación y cutout por su cuenta; `isolate` y `ncc`
emiten sus propios programas por separado.

```mermaid
sequenceDiagram
    actor U as Usuario
    participant C as cam-cli
    participant D as Documento (.cmc)
    participant P as Post (.pp)
    participant F as Archivos de salida
    U->>C: validate plano.cmc
    C->>D: leer y validar
    C-->>U: valid: N layer(s) … (stdout, exit 0)
    U->>C: import plano.dxf --out plano.cmc
    C->>F: escribir plano.cmc
    C-->>U: reporte (stdout) + wrote … (stderr)
    U->>C: isolate plano.cmc --diameter 0.2 --post grbl.pp --out aislado.nc
    C->>D: leer toolpaths Isolation
    C->>P: leer y parsear
    C->>F: escribir aislado.nc
    C-->>U: reporte (stderr), exit 0
    U->>C: ncc plano.cmc --diameter 0.8 --post grbl.pp --out despeje.nc
    C->>P: leer y parsear
    C->>F: escribir despeje.nc
    C-->>U: reporte (stderr), exit 0
    U->>C: cutout plano.cmc --diameter 2 --post grbl.pp --out corte.nc
    C->>P: leer y parsear
    C->>F: escribir corte.nc
    C-->>U: reporte (stderr), exit 0
    U->>C: program plano.cmc --drill plano.drl --cut-depth 1.6 --diameter 2 --post grbl.pp --out board.nc
    C->>P: leer y parsear
    C->>F: escribir board.nc
    C-->>U: reporte de hits y movimientos (stderr), exit 0
    U->>C: export plano.cmc --format svg --out plano.svg
    C->>F: escribir plano.svg
    C-->>U: wrote … (stderr), exit 0
```

Un fallo en cualquier paso termina el flujo con el código de la tabla de arriba y
`error: <mensaje>` en stderr; nada se escribe a medias, porque cada escritura de archivo va por un
temporal y un rename (`src-tauri/crates/cam-cli/src/commands/export.rs:101-138`,
`src-tauri/crates/cam-cli/src/commands/cutout.rs:596-626`).

## Open questions

- `TBD (owner: TBD)`: el código `7` figura en la documentación del módulo
  (`src-tauri/crates/cam-cli/src/lib.rs:9`) pero no lo produce ningún constructor de `Failure` ni
  aparece en `--help` (`src-tauri/crates/cam-cli/src/lib.rs:150-155`). No se puede afirmar si es contrato vigente o promesa retirada
  sin una decisión del owner.
- `TBD (owner: TBD)`: el texto de `--help` describe `parts` con `--entity/--instances/--id/--name`
  (`src-tauri/crates/cam-cli/src/lib.rs:129-130`), pero el parser solo acepta `--csv`, `--layer` y
  `--out` (`src-tauri/crates/cam-cli/src/pieces.rs:59-87`). Falta decidir cuál de los dos es la
  fuente correcta.
