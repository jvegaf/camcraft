---
title: Feature — flujos de autoría
owner: TBD
sources:
  - src-tauri/src/lib.rs
  - src-tauri/crates/cam-app/src/authoring.rs
  - src-tauri/crates/cam-app/src/command.rs
  - src-tauri/crates/cam-app/src/lib.rs
  - src/lib/components/organisms/OperationInspector.svelte
verified: 0c19419
status: current
---

# Flujos

Dos flujos, los dos con una negativa posible en dos niveles distintos: la guarda de autoría (que dice
qué entidad y qué hacía falta) y la validación del documento (que dice qué invariante se rompió). En
los dos casos la negativa deja el documento **y** el historial intactos.

## Añadir un toolpath

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Insp as OperationInspector
    participant Host as "toolpath_add"
    participant Guard as "authoring::add_toolpath"
    participant Cmd as "Command::AddToolpath"
    participant App as "AppState::execute"

    P->>Insp: elige operación, herramienta, nombre y origen
    Insp->>Host: invoke toolpath_add { request: { toolpathId, name, layerId, toolId, toolNumber, operation } }
    Host->>Guard: add_toolpath(request)
    Guard->>Guard: resolve_selection: una sola forma, la capa existe
    Guard->>Guard: check_selection: no vacía, cada entidad existe, encaja, cerrada, capa mecanizable
    alt la guarda se niega
        Guard-->>Host: AuthoringError (p. ej. WrongEntityKind)
        Host-->>Insp: toolpath_entity_kind_mismatch con el id de la entidad
        Note over App: no se llamó a execute: ni documento ni paso de historial
    else la guarda pasa
        Guard->>Guard: nombre no vacío
        alt el nombre está en blanco
            Guard-->>Host: EmptyToolpathName
            Host-->>Insp: toolpath_command_refused
        else hay nombre
            Guard->>Cmd: execute(AddToolpath)
            Cmd->>App: aplica sobre una copia del documento
            App->>App: validate()
            alt la copia no valida
                App-->>Host: CommandError::Invalid
                Host-->>Insp: toolpath_command_refused, nada cambió
            else valida
                App->>App: sustituye el documento y apunta la instantánea
                App-->>Host: CommandOutcome
                Host-->>Insp: CamOperationsDto con la lista ya actualizada
            end
        end
    end
```

Los pasos de la guarda y sus códigos de error están en la tabla de [README](README.md).
La respuesta no es un booleano: es la lista de toolpaths que la página vuelve a pintar, porque el
inspector y el navegador leen lo mismo (`cam_operations`, `src-tauri/src/lib.rs:2112`).

El payload va envuelto en `request` porque el comando toma un único `AddToolpathRequestDto`
(`src-tauri/src/lib.rs:1184`, `:453-477`). Ese DTO acepta las dos formas de selección —`entityIds` o
`layerId`, nunca las dos—, pero el inspector manda siempre `layerId`, la capa seleccionada en el
navegador (`OperationInspector.svelte:769-805`). `toolpath_set_selection` acepta las mismas dos formas
y ninguna página lo llama hoy (`src-tauri/src/lib.rs:1197`).

## Qué operación se puede elegir

El selector de creación del inspector no decide por su cuenta: `cam_context` publica por capa
`authorableOperations`, que es la proyección de la matriz que vive junto a la guarda
(`cam_app::authoring::OPERATION_REQUIREMENTS`, `authorable_operations_for_layer`). El panel ofrece
exactamente esa lista cruzada con las variantes para las que tiene formulario —hoy `isolation`,
`cutout` y `drilling`; `non_copper_clear` y `panelize` son autorables desde el tramo 146 (O21, S18,
`PANELIZE` en `src-tauri/crates/cam-app/src/authoring.rs:583-586`) pero no tienen formulario, y
`paint` no tiene estrategia—. Una capa publica `[]` cuando no lleva geometría que alguna operación consuma,
cuando su rol no es fuente de mecanizado o cuando mezcla tipos de entidad, porque la guarda rechazaría
la selección entera.

Qué rol es fuente de mecanizado lo decide el modelo, no el cable: `LayerRole::is_machinable`
(`cam-model/src/lib.rs`) rechaza `keepout`, `silk` y `mask`, y acepta el resto. La máscara de
soldadura se expone y se revela y la serigrafía se imprime: a ninguna de las dos la toca un cortador,
así que un toolpath sobre ellas mecanizaría geometría que la placa nunca pide cortar. `keepout` se
rechaza por lo que el propio rol dice —«áreas donde la herramienta no debe entrar»—. El contorno
(`outline`) sigue siendo mecanizable, porque `cutout` lo sigue para separar la placa del panel
(129 T3b, S7).

La habilitación no sustituye al rechazo: una petición que llegue igual a `toolpath_add` se rechaza con
`toolpath_entity_kind_mismatch`, `toolpath_layer_unmachinable` o `toolpath_entity_open_contour`, y el
documento y el historial quedan intactos (129 T3, S7).

## Editar geometría

```mermaid
sequenceDiagram
    autonumber
    actor P as Persona
    participant Page as "página /workbench"
    participant Host as "geometry_move, delete, combine, subtract"
    participant Cmd as "Command"
    participant App as "AppState::execute_with_outcome"

    P->>Page: mover, borrar, combinar o restar la selección
    Page->>Host: invoke geometry_* { request }
    Host->>Cmd: TransformEntities, DeleteEntities, CombineEntities o SubtractEntities
    Cmd->>App: aplica sobre una copia
    App->>App: validate()
    alt la copia no valida
        alt una entidad citada por un toolpath
            App-->>Host: EntityCitedByToolpath
            Host-->>Page: geometry_entity_cited, nada cambió
        else un contorno abierto donde hace falta cerrado
            App-->>Host: OpenContour
            Host-->>Page: geometry_entity_open_contour, nada cambió
        else otra negativa
            App-->>Host: el error de la kernel o del modelo
            Host-->>Page: geometry_edit_refused
        end
    else valida
        App->>App: sustituye el documento y apunta una sola instantánea
        App-->>Host: CommandOutcome con created_entities
        Host-->>Page: GeometryEditDto (documento, historyDepth, canUndo, canRedo, ids creados y consumidos)
    end
```

Cada edición es **un** paso de deshacer, aunque consuma varias entidades: el `removed_entities` que la
respuesta publica lo calcula el adaptador del payload —combinar consume todas menos la primera, restar
consume el sustraendo— y no la lista real de ids destruidos (`src-tauri/src/lib.rs:598-663`).

## Qué no ocurre

- **No hay reintento ni fusión de ediciones**: una negativa se informa y la persona vuelve a
  seleccionar.
- **Los cuatro comandos `geometry_*` no tienen hoy ningún consumidor en la interfaz**: están
  registrados (`src-tauri/src/lib.rs:2343-2348`) y probados por el host, pero ninguna página los
  invoca (`grep geometry_move|geometry_delete|geometry_combine|geometry_subtract` sobre `src/` no
  devuelve llamadas). El camino de la persona para editar geometría hoy es el dibujo y el borrado por
  comando interno, no estos payloads.
- **La vista no se entera de una edición de geometría**: ninguna página llama a `geometry_*`, así que
  tampoco hay quien incremente `boardRevision`, la señal con la que `BoardCanvas` vuelve a pedir
  `board_geometry` (`workbench.svelte.ts:230`). Lo único que hoy la incrementa es la importación de una <!-- citations-check: no-symbol -->
  carpeta y el cambio de visibilidad de una capa (`workbench.svelte.ts:546`).
- **La herramienta se escoge, no se valida**: `toolpath_add` y `toolpath_set_tool` aceptan cualquier
  número; el rechazo por número inexistente ocurre al generar el programa
  ([tool-library](../tool-library/README.md)).
