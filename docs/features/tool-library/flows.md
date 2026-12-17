---
title: Feature — flujos de la biblioteca de herramientas
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/crates/cam-store/src/tool_edit.rs
  - src-tauri/crates/cam-store/src/tool_file.rs
  - src/lib/components/organisms/ToolLibraryWindow.svelte
  - src/lib/components/organisms/ToolLibraryPanel.svelte
  - src/lib/components/organisms/ToolLibraryPage.svelte
  - src/lib/components/organisms/toolLibrary.ts
verified: 0c19419
status: current
---

# Flujos

Los cuatro flujos que escriben la biblioteca comparten el mismo cerrojo del proceso y el mismo escritor
del store. La diferencia es de dónde sale la identidad de la herramienta: en un guardado, de la fila que
ya existe; en una creación, de una derivada de la biblioteca tal como está ahora; en una duplicación, de
la fila copiada más un id y un número frescos. Todos se disparan desde el modal `Tool library`
(`ToolLibraryWindow`), que hospeda el panel; ya no forman parte de Preferencias.

Importar y exportar son los dos únicos flujos que tocan un archivo fuera de `tools.sqlite`.

## Guardar una herramienta

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Win as ToolLibraryWindow
    participant Panel as ToolLibraryPanel
    participant Host as "tool_library_save"
    participant Store as "cam_store::ToolLibrary"

    P->>Panel: edita nombre, número, filos, tipo y geometría (borrador)
    P->>Win: Save changes
    Win->>Panel: save()
    Panel->>Host: invoke { request: ToolSaveRequest }
    Host->>Host: toma TOOL_LIBRARY_WRITE
    alt el cerrojo está envenenado
        Host-->>Panel: tool_library_write_poisoned, no se escribió nada
    else hay cerrojo
        Host->>Host: read_tool_library (solo lectura, dentro del cerrojo)
        alt el id no está en la biblioteca
            Host-->>Panel: tool_not_found
        else la herramienta existe
            Host->>Host: asigna name, number y flutes del request
            Host->>Store: apply_kind_change (solo si el request trae kind)
            Host->>Host: superpone la geometría tri-estado del request
            Host->>Host: check_kind_invariants sobre la herramienta final
            Host->>Store: open (crea o migra) y save_tool
            Store->>Store: validate_tool
            alt valida
                Store-->>Host: 3 upserts en una transacción
                Host-->>Panel: ToolDetailDto escrito
                Panel->>Panel: limpia el borrador y relee tool_detail y el árbol
            else no valida
                Store-->>Host: ToolProblem
                Host-->>Panel: tool_invalid con la frase del problema
            end
        end
    end
    alt el guardado falló
        Panel-->>Win: false, el modal no se cierra
    else se escribió
        Panel-->>Win: true, el modal puede cerrarse
    end
```

Detalles del diagrama que cuestan un bug si se cambian:

- **La lectura va dentro del cerrojo, no antes** (`save_tool_under_write_lock`,
  `src-tauri/src/lib.rs:1874`). Una instantánea tomada fuera devolvería los valores viejos de todos los
  campos que el guardado no edita.
- **El payload expresa lo que se puede editar, y nada más.** `ToolSaveRequest` lleva `id`, `name`,
  `number`, `flutes`, `kind` y siete claves de geometría con `deny_unknown_fields`
  (`src-tauri/src/lib.rs:1669`), así que un intento de escribir un avance o un `spindle_dir` es un
  payload rechazado, no un campo ignorado en silencio.
- **La geometría es tri-estado.** Una clave ausente significa «no lo cambies», un `null` explícito
  significa «bórralo» y un número significa «ponlo» (`deserialize_tri_state_f64`,
  `src-tauri/src/lib.rs:1735`). El panel solo envía las claves que el borrador cambió
  (`ToolLibraryPanel.svelte:420`).
- **El tipo se aplica antes que la geometría explícita.** `apply_kind_change` deriva, re-siembra y
  rellena dependientes del tipo; después la superposición explícita gana, y después
  `check_kind_invariants` se re-verifica sobre la herramienta final, de modo que un valor explícito no
  puede saltarse una invariante del tipo (`src-tauri/src/lib.rs:1801-1846`). Un *slug* que el build no
  conoce es `tool_kind_unknown`.
- **Después del guardado, la lectura de confirmación es un resultado aparte.** Si `tool_detail` falla
  tras una escritura que sí se hizo, el panel muestra el registro que devolvió el guardado, informa del
  error de lectura, refresca el árbol y **no** vuelve a ofrecer el borrador para reintentar
  (`ToolLibraryPanel.svelte:447-493`): reintentar escribiría otra vez lo que ya está.

## Crear una herramienta

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Panel as ToolLibraryPanel
    participant Host as "tool_library_create"
    participant Store as "cam_store::ToolLibrary"

    P->>Panel: + New
    Panel->>Host: invoke { request: { name: "New tool" } }
    Host->>Host: toma TOOL_LIBRARY_WRITE
    Host->>Store: open (crea o migra el archivo)
    alt el archivo no se puede abrir para escribir
        Store-->>Host: StoreError
        Host-->>Panel: tool_library_unwritable
    else abierto
        Host->>Store: library.tools() (misma conexión, dentro del cerrojo)
        Host->>Host: fresh_tool_id → tool-<n> libre
        Host->>Host: free_tool_number → el menor número libre de la instantánea
        Host->>Store: new_tool(id, name, number) y save_tool
        alt no valida o la escritura falla
            Host-->>Panel: tool_invalid o tool_library_unwritable
        else creada
            Host-->>Panel: ToolDetailDto de la herramienta nueva
            Panel->>Panel: la selecciona y relee el árbol
        end
    end
```

Lo que la creación **no** decide: la forma, el diámetro y los filos salen de
`cam_store::tool_edit::new_tool` —una fresa plana de 6 mm y dos filos, sin avances— (`tool_edit.rs:421`),
y el nombre del placeholder de la página (`NEW_TOOL_NAME`, `ToolLibraryPanel.svelte:220`). Ningún número
lo inventa el comando: `next_tool_number` (`tool_edit.rs:905`) devuelve el hueco más bajo, y
`free_tool_number` (`src-tauri/src/lib.rs:2817`) lo verifica contra la instantánea con la que se escribe.

## Duplicar una herramienta

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Page as ToolLibraryPage
    participant Panel as ToolLibraryPanel
    participant Host as "tool_library_duplicate"
    participant Store as "cam_store::ToolLibrary"

    P->>Page: Duplicate (deshabilitado sin selección)
    Page->>Panel: onduplicate()
    Panel->>Host: invoke { request: { id } }
    Host->>Host: toma TOOL_LIBRARY_WRITE
    Host->>Store: open (crea o migra) y library.tools()
    alt el id no está en la biblioteca
        Host-->>Panel: tool_not_found, no se escribió nada
    else existe
        Host->>Host: fresh_tool_id y free_tool_number
        Host->>Store: duplicate_tool(original, id, number) y save_tool
        Store->>Store: validate_tool de la copia
        alt la copia no valida
            Host-->>Panel: tool_invalid
        else escrita
            Host-->>Panel: ToolDetailDto de la copia
            Panel->>Panel: selecciona la copia y relee el árbol
        end
    end
```

La copia conserva la forma, los avances y los valores de geometría, y cambia tres cosas: el id de
geometría, el id de los datos de corte (`<id>-cut`) y el nombre, que pasa a ser el original más
`" (copy)"` (`duplicate_tool`, `tool_edit.rs:921`). Un fallo deja el árbol y la selección como estaban y
se informa en la línea de error del modal (`ToolLibraryPanel.svelte:313`).

## Importar y reemplazar

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Panel as ToolLibraryPanel
    participant Dlg as "@tauri-apps/plugin-dialog"
    participant Peek as "tool_library_import_peek"
    participant Host as "tool_library_import"
    participant Store as "cam_store::tool_file + ToolLibrary"

    P->>Panel: Import… o Replace…
    Panel->>Dlg: open({ filters: json })
    Dlg-->>Panel: path o null (cancelado, no se escribe)
    alt no hay ruta (el diálogo se canceló)
        Panel->>Panel: no se invoca nada; la biblioteca queda como estaba
    else hay ruta
        opt Replace
            Panel->>Peek: invoke { path }
            alt el peek falla
                Peek-->>Panel: rechazo; el panel lo lleva a su línea de error
                Panel->>Panel: no se invoca tool_library_import; la biblioteca queda como estaba
            else el peek responde
                Peek-->>Panel: { count, fingerprint }
                Panel->>Dlg: ask(mensaje con el conteo actual y el del archivo)
                Dlg-->>Panel: true o false
            end
        end
        alt el modo es replace y el ask responde false
            Panel->>Panel: no se invoca nada; la biblioteca queda como estaba
        else se invoca (una importación, o el reemplazo confirmado)
            Panel->>Host: invoke { path, mode, expectedFingerprint? }
            Host->>Host: fs::read_to_string(path)
            alt el archivo no se puede leer
                Host-->>Panel: tool_import_unreadable
            else leído
                alt expectedFingerprint presente y el archivo cambió
                    Host-->>Panel: tool_import_changed_since_confirm
                else la huella coincide, o el request no trae huella que comparar
                    Host->>Store: from_json (valida todas antes de usar ninguna)
                    alt el archivo no es válido
                        Host-->>Panel: tool_import_malformed_json, _not_library, _unsupported_version, _unknown_kind o _invalid_tool
                    else válido
                        alt el modo es replace, la biblioteca ya tiene herramientas y no hay expectedFingerprint
                            Host-->>Panel: tool_import_fingerprint_required (bajo el cerrojo, sin borrar ni modificar herramientas)
                        else
                            Host->>Store: replace_tools (replace) o fusión con is_duplicate_import (add)
                            Host-->>Panel: { added, skipped, replaced }
                            Panel->>Panel: relee el árbol; un replace limpia la selección
                        end
                    end
                end
            end
        end
    end
```

La confirmación de un reemplazo existe solo si el `peek` responde: el panel envuelve el `peek` y la
pregunta en el mismo `try` (`replaceLibrary`, `ToolLibraryPanel.svelte:350`), así que un `peek` que
falla —o que responde sin huella— va a la línea de error del modal y **no** invoca
`tool_library_import`: la biblioteca queda como estaba, y el reemplazo ni siquiera llega a preguntar.

Qué distingue a los dos modos, ambos dentro del cerrojo:

- **`add`** lee la biblioteca, recorre el archivo en su orden y descarta como duplicada toda herramienta
  que colisione por id, nombre (recortado, sin distinguir mayúsculas) o número
  (`is_duplicate_import`, `tool_edit.rs:950`). El resultado lleva `added` y `skipped`, y `replaced` es
  `0` (`tool_import_impl`, `src-tauri/src/lib.rs:3126`).
- **`replace`** valida **todo** el archivo antes de borrar nada y escribe el conjunto en una sola
  transacción que empieza vaciando `tool_entity`, `tool_cutting_data` y `tool_geometry`
  (`replace_tools`, `tool_edit.rs:310`). El resultado trae `added` = tamaño del archivo, `skipped` = `0`
  y `replaced` = herramientas que había antes.
- **La confirmación se ata a los bytes revisados**: `import_peek` devuelve un FNV-1a de 64 bits del
  contenido (`tool_file_fingerprint`, `src-tauri/src/lib.rs:3071`) y el import lo compara antes de
  escribir, de modo que un reemplazo destructivo no puede aplicarse a un archivo que cambió después de
  la confirmación.
- **La huella no es opcional cuando hay algo que perder**: si el reemplazo destruiría herramientas
  (la biblioteca ya tiene al menos una), un request sin `expectedFingerprint` se rechaza con
  `tool_import_fingerprint_required` sin tocar ninguna herramienta, y el conteo se lee dentro del
  mismo cerrojo que hace el reemplazo (`tool_import_impl`, `src-tauri/src/lib.rs:3126`–`src-tauri/src/lib.rs:2955`). La confirmación deja de
  depender solo de la interfaz: un llamante que se saltea el `ask` ya no vacía por olvido la
  biblioteca que nadie revisó. Lo que la guarda no hace es probar que una persona confirmó —quien
  puede nombrar el archivo pide el `peek` y usa la misma huella—. `mode: "add"` no cambia, y un
  reemplazo sobre una biblioteca vacía o inexistente sigue sin exigir la huella: es el flujo de
  exportar e importar en una instalación nueva, donde no hay nada que perder.

## Exportar

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Panel as ToolLibraryPanel
    participant Dlg as "@tauri-apps/plugin-dialog"
    participant Host as "tool_library_export"

    P->>Panel: Export…
    Panel->>Dlg: save({ defaultPath: "tool-library.json" })
    Dlg-->>Panel: path o null (cancelado)
    alt no hay ruta (el diálogo se canceló)
        Panel->>Panel: no se invoca nada; no se escribe ningún archivo
    else hay ruta
        Panel->>Host: invoke { path }
        Host->>Host: read_tool_library (solo lectura, sin cerrojo)
        Host->>Host: cam_store::tool_file::to_json
        alt no se puede serializar o escribir
            Host-->>Panel: tool_export_serialize_failed o tool_export_write_failed
        else escrito
            Host-->>Panel: { count }
            Panel->>Panel: avisa "Exported N tools."
        end
    end
```

La exportación no toma el cerrojo de escritura porque solo lee: si otra escritura entra entre la lectura
y el `fs::write`, el archivo exportado es la instantánea que se leyó, no una mezcla.

## Caminos de negativa, todos estructurados

| Situación | Código | Dónde nace |
|---|---|---|
| no hay directorio de datos | `tool_library_path_missing` | `tool_library_path`, `src-tauri/src/lib.rs:2381` |
| el cerrojo está envenenado | `tool_library_write_poisoned` | `lock_or_refuse`, `src-tauri/src/lib.rs:2349` |
| el id no existe al guardar o duplicar | `tool_not_found` | `save_tool_under_write_lock`, `src-tauri/src/lib.rs:2846`; `duplicate_tool_under_write_lock`, `src-tauri/src/lib.rs:2971` |
| el *slug* de tipo no se conoce | `tool_kind_unknown` | `save_tool_under_write_lock`, `src-tauri/src/lib.rs:2846` |
| la herramienta no pasa la validación general o la del tipo | `tool_invalid` | `tool_write_error`, `src-tauri/src/lib.rs:2711`; `apply_kind_change` (`src-tauri/src/lib.rs:2878`)/`check_kind_invariants` (`src-tauri/src/lib.rs:2913`) |
| la biblioteca no se puede abrir para escribir | `tool_library_unwritable` | `open_tool_library_for_write`, `src-tauri/src/lib.rs:2699`; `tool_write_error`, `src-tauri/src/lib.rs:2711` |
| la biblioteca no se puede leer | `tool_library_unreadable` | `tool_library_read_error`, `src-tauri/src/lib.rs:2399`; `read_tool_library`, `src-tauri/src/lib.rs:2410` |
| el archivo de importación no se puede leer | `tool_import_unreadable` | `tool_import_read_error`, `src-tauri/src/lib.rs:3081` |
| el archivo no es JSON | `tool_import_malformed_json` | `tool_import_parse_error`, `src-tauri/src/lib.rs:3088` |
| el archivo declara otro `format` | `tool_import_not_library` | ídem, `src-tauri/src/lib.rs:2750` |
| el archivo declara otra `version` | `tool_import_unsupported_version` | ídem, `src-tauri/src/lib.rs:2754` |
| el archivo nombra un tipo desconocido | `tool_import_unknown_kind` | ídem, `src-tauri/src/lib.rs:2758` |
| alguna herramienta del archivo no valida | `tool_import_invalid_tool` | ídem, `src-tauri/src/lib.rs:2762` |
| el archivo cambió tras la confirmación | `tool_import_changed_since_confirm` | `tool_import_impl`, `src-tauri/src/lib.rs:3126` |
| el reemplazo destruiría herramientas y no trae huella | `tool_import_fingerprint_required` | `tool_import_impl`, `src-tauri/src/lib.rs:3126-3166` |
| la biblioteca no se puede serializar | `tool_export_serialize_failed` | `tool_export_impl`, `src-tauri/src/lib.rs:3200` |
| el archivo de exportación no se puede escribir | `tool_export_write_failed` | `tool_export_write_error`, `src-tauri/src/lib.rs:3119` |

La frase de cada negativa de validación es la del store (`ToolProblem::sentence`,
`cam-store/src/tool_edit.rs:76`), no una paráfrasis del adaptador: la regla y su redacción viven en un
solo sitio. Las negativas del archivo también son del store (`ToolFileError`), y el adaptador solo les
asigna su código.

## Qué no ocurre

- **No hay guardado parcial**: `save_tool` valida y escribe las tres filas en una transacción
  (`tool_edit.rs:250`), y una negativa no cambia ningún byte. `replace_tools` valida la lista completa
  antes de borrar la primera fila (`tool_edit.rs:310`), así que un archivo con una herramienta mala deja
  la biblioteca como estaba.
- **No hay bloqueo entre procesos**: el cerrojo es un `Mutex` estático de este proceso, el único
  escritor del archivo; un segundo proceso que escriba la misma biblioteca queda fuera del alcance de
  esta garantía (`src-tauri/src/lib.rs:1264-1275`).
- **No hay concurrencia optimista**: no existe columna de versión ni comparación antes de escribir. La
  única comparación es la del archivo de importación, y protege la confirmación de un reemplazo, no la
  escritura de una herramienta.
- **No hay reintento automático** en ninguno de estos flujos: un comando que falla devuelve su código y
  el panel lo muestra; reintentar es una acción de la persona.
