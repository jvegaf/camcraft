---
title: Feature — flujos de la biblioteca de herramientas
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/crates/cam-store/src/tool_edit.rs
  - src/lib/components/organisms/ToolLibraryWindow.svelte
  - src/lib/components/organisms/ToolLibraryPanel.svelte
verified: 53974f4
status: current
---

# Flujos

Los dos flujos que escriben la biblioteca comparten el mismo cerrojo del proceso y el mismo escritor
del store. La diferencia es de dónde sale la identidad de la herramienta: en un guardado, de la fila
que ya existe; en una creación, de una derivada de la biblioteca tal como está ahora. Ambos se
disparan desde la ventana `Tool library` (`ToolLibraryWindow`), que hospeda el panel; ya no forman
parte de Preferencias.

## Guardar una herramienta

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Win as ToolLibraryWindow
    participant Panel as ToolLibraryPanel
    participant Host as "tool_library_save"
    participant Store as "cam_store::ToolLibrary"

    P->>Panel: edita nombre, número o filos (borrador, sin escribir)
    P->>Win: Save changes
    Win->>Panel: save()
    Panel->>Host: invoke tool_library_save { request: { id, name, number, flutes } }
    Host->>Host: toma TOOL_LIBRARY_WRITE
    alt el cerrojo está envenenado
        Host-->>Panel: tool_library_write_poisoned, no se escribió nada
    else hay cerrojo
        Host->>Host: read_tool_library (solo lectura, dentro del cerrojo)
        alt el id no está en la biblioteca
            Host-->>Panel: tool_not_found
        else la herramienta existe
            Host->>Host: asigna solo name_format, tool_number y num_flutes
            Host->>Store: open (crea o migra) y save_tool
            Store->>Store: validate_tool
            alt la herramienta no valida
                Store-->>Host: ToolProblem
                Host-->>Panel: tool_invalid con la frase del problema
            else valida
                Store->>Store: transacción: 3 upserts (geometría, corte, unión)
                Store-->>Host: ok
                Host-->>Panel: ToolDetailDto escrito
                Panel->>Panel: limpia el borrador y vuelve a leer tool_detail y el árbol
            end
        end
    end
    alt el guardado falló
        Panel-->>Win: false, la ventana no se cierra
    else se escribió
        Panel-->>Win: true, la ventana puede cerrarse
    end
```

Tres detalles que el diagrama muestra y que cuestan un bug si se cambian:

- **La lectura va dentro del cerrojo, no antes** (`save_tool_under_write_lock`,
  `src-tauri/src/lib.rs:1727`). Una instantánea tomada fuera devolvería los valores viejos de todos los
  campos que el guardado no edita.
- **El payload solo puede expresar tres campos.** `ToolSaveRequest` lleva `id`, `name`, `number` y
  `flutes`, con `deny_unknown_fields` (`src-tauri/src/lib.rs:1650`), así que un intento de escribir un
  diámetro o un avance es un payload rechazado, no un campo ignorado en silencio.
- **Después del guardado, la lectura de confirmación es un resultado aparte.** Si
  `tool_detail` falla tras una escritura que sí se hizo, la página muestra el registro que devolvió el
  guardado, informa del error de lectura y **no** vuelve a ofrecer el borrador para reintentar
  (`ToolLibraryPanel.svelte:194-235`): reintentar escribiría otra vez lo que ya está.

## Crear una herramienta

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Panel as ToolLibraryPanel
    participant Host as "tool_library_create"
    participant Store as "cam_store::ToolLibrary"

    P->>Panel: + New
    Panel->>Host: invoke tool_library_create { request: { name } }
    Host->>Host: toma TOOL_LIBRARY_WRITE
    Host->>Store: open (crea o migra el archivo)
    alt el archivo no se puede abrir para escribir
        Store-->>Host: StoreError
        Host-->>Panel: tool_library_unwritable
    else abierto
        Host->>Store: tools() (misma conexión, dentro del cerrojo)
        Host->>Host: fresh_tool_id → tool-<n> libre
        Host->>Host: free_tool_number → el menor número libre, verificado contra la instantánea
        Host->>Store: save_tool(new_tool(...))
        alt no valida o la escritura falla
            Host-->>Panel: tool_invalid o tool_library_unwritable
        else creada
            Host-->>Panel: ToolDetailDto de la herramienta nueva
            Panel->>Panel: la selecciona y relee el árbol
        end
    end
```

Lo que la creación **no** decide: la forma, el diámetro y los filos salen de
`cam_store::tool_edit::new_tool` —una fresa plana de 6 mm y dos filos, sin avances—, y el nombre del
placeholder de la página (`NEW_TOOL_NAME`, `ToolLibraryPanel.svelte:88`). Ningún número lo inventa el
comando.

## Caminos de negativa, todos estructurados

| Situación | Código | Dónde nace |
|---|---|---|
| no hay directorio de datos | `tool_library_path_missing` | `tool_library_path`, `src-tauri/src/lib.rs:1332` |
| el cerrojo está envenenado | `tool_library_write_poisoned` | `lock_or_refuse`, `src-tauri/src/lib.rs:1300` |
| el id no existe al guardar | `tool_not_found` | `save_tool_under_write_lock`, `src-tauri/src/lib.rs:1734` |
| la herramienta no pasa la validación | `tool_invalid` | `tool_write_error`, `src-tauri/src/lib.rs:1632` |
| la biblioteca no se puede abrir para escribir | `tool_library_unwritable` | `open_tool_library_for_write`, `src-tauri/src/lib.rs:1620` |
| la biblioteca no se puede leer | `tool_library_unreadable` | `tool_library_read_error`, `src-tauri/src/lib.rs:1350` |

La frase de cada negativa es la del store (`ToolProblem::sentence`,
`cam-store/src/tool_edit.rs:72`), no una paráfrasis del adaptador: la regla y su redacción viven en un
solo sitio.

## Qué no ocurre

- **No hay guardado parcial**: `save_tool` valida y escribe las tres filas en una transacción
  (`tool_edit.rs:241`), y una negativa no cambia ningún byte.
- **No hay bloqueo entre procesos**: el cerrojo es un `Mutex` estático de este proceso, el único
  escritor del archivo; un segundo proceso que escriba la misma biblioteca queda fuera del alcance de
  esta garantía (`src-tauri/src/lib.rs:1281-1291`).
- **No hay concurrencia optimista**: no existe columna de versión ni comparación antes de escribir.
