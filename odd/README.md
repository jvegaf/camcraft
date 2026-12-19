---

## page-id: 36

# `odd/` — cómo se lee y cómo se escribe

Cada feature del proyecto vive en un documento propio bajo `odd/tasks/`: qué se pidió, con qué specs, qué
tareas lo entregan y qué pasó. Esta carpeta no es un diario ni un plan de producto; el plan de product está
en [`../docs/planning/ROADMAP_CAMCRAFT.md`](../docs/planning/ROADMAP_CAMCRAFT.md) y la arquitectura en
[`../docs/planning/SYSTEM_DESIGN_CAMCRAFT.md`](../docs/planning/SYSTEM_DESIGN_CAMCRAFT.md).

## Por dónde se entra

**[`tasks/INDEX.md`](tasks/INDEX.md)**. Una línea por tarea, en el orden en que entraron al proyecto, con el
estado que declara su propio documento, la fecha del primer commit y el último commit que la tocó. Si tenés
que abrir un solo archivo de `odd/`, es ése.

## El nombre de las tareas

```
odd/tasks/038-offset-exact.md
          └┬┘ └────┬────┘
           │       └── el slug: qué es, en kebab-case, sin cambiar nunca
           └────────── el número: cuándo entró, para que `ls` cuente la historia
```

- **Tres dígitos, desde `001`.** Se asignan en orden de **primer commit**, no por milestone ni por carpeta:
  el orden alfabético de antes ponía `camui-shell.md` antes que `m0-foundation.md`, y no decía nada.
- **El número no cambia nunca.** Una tarea nueva toma el siguiente libre. Nada se renumera, así que un
  número que leíste en un commit, en un review o en un comentario de código sigue apuntando a lo mismo
  dentro de un año.
- **Desempate**: dos tareas del mismo día se ordenan por el nombre anterior, en orden alfabético, que es lo
  que dejó `m0`, `m1`, `m2`… en el orden en que efectivamente se hicieron.
- **El slug es estable**, así que buscar `offset-exact` sigue funcionando con o sin número.

Los documentos más viejos que el esquema usan `NNN-` desde el principio; no hay dos convenciones.

## Qué tiene adentro un documento de tarea

Cuatro bloques, siempre en este orden:

1. **Encabezado** de dos o tres líneas: qué es y para qué.
2. **`## Specs`** — lo que el owner pidió, numerado `S1`, `S2`… Las citas van **verbatim**; los requisitos
   no se resumen ni se amplían. Si un requisito cambia, se agrega la entrada al Log con la cita nueva y se
   reescribe sólo el `S#` afectado.
3. **`## Tasks`** — una línea por tarea: ID, specs que cubre, ruta (inline, worker) y el commit que la
   sostiene.
4. **`## Log`** — `L1` es el pedido original, verbatim. Después, correcciones del owner, evidencia medida y
   decisiones. Es lo último del archivo a propósito: quien lee para trabajar lee hasta ahí y no necesita
   el resto.

## El resto de la carpeta

- **`roadmap/`** — la historia del producto anterior (2.5D, M0–M15), partida por milestone. Se entra por
  [`roadmap/index.md`](roadmap/index.md). No es el plan vigente.
- **`archive/pre-pivot.md`** — la definición de producto, el stack y la arquitectura de antes del pivot,
  guardados sólo como historia.
- **`reports/`** — mediciones que sobreviven a la sesión que las hizo.

## El espejo en Engram (lo que lee el sidebar)

El sidebar de Engram **no lee el filesystem**: su línea `ODD 3/8 done` sale de memorias cuyo
`topic_key` es exactamente `odd/<NNN>-<slug>/tasks` y cuyo contenido tiene una forma canónica: un
encabezado `# ODD Feature: <título>`, **una** sección `## Tasks`, y una línea por tarea como ésta,
con el estado en `pending`, `in_progress`, `blocked`, `done` o `cancelled`.

```
- [ ] `T1` **in_progress** — qué entrega la tarea
```

Cualquier otra forma se cuenta como diagnóstico y la ficha no aparece, que es por qué un repo con
cuarenta documentos puede decir `ODD no tracked feature`.

`scripts/odd-mirror.mjs` proyecta los documentos de `tasks/` a esa forma y los guarda en Engram sin
perder lo que ya estaba guardado ahí (va debajo de `## Source`, fuera de lo que el sidebar lee):

- `just odd-mirror-dry` imprime lo que escribiría, sin escribir nada.
- `just odd-mirror` espeja las fichas abiertas; `node scripts/odd-mirror.mjs --all` espeja también las
delivered y `--only 141,142` las nombra una por una.

El documento del repo sigue siendo el registro: se edita él y se vuelve a correr el espejo. El estado
sale de la columna `estado` de [`tasks/INDEX.md`](tasks/INDEX.md), del commit anotado en la línea de la
tarea y de las palabras de estado de esa línea — nunca de una suposición: una ficha sin fila en el
índice no se espeja, y el comando lo dice nombrando el archivo.

## Cómo se empieza una tarea nueva

1. Tomá el número siguiente al más alto de `tasks/`.
2. Escribí el documento con los cuatro bloques, con `L1` citando el pedido tal cual.
3. Sumá su fila a `tasks/INDEX.md`.
4. Si la tarea toca un archivo del repo, su ruta va en `## Tasks`; el commit se anota cuando existe.

## Worktrees y reclamo de tareas (obligatorio para desarrollo paralelo)

- **Un agente = un worktree = una tarea.** Cada tarea tomada de `tasks/INDEX.md` debe trabajarse en su propio git worktree (fuera del árbol principal), en una rama dedicada (`feat/NNN-<slug>`).
- **Crear el worktree en el repo.** `just worktree N` crea `.worktrees/N` y la rama `feat/N-<slug>` a partir del documento de la tarea; entrá con `cd .worktrees/N`.
- **Reclamar antes de editar.** Antes del primer write, reclamá la tarea (marcala `in progress` en `tasks/INDEX.md`, registrá branch/worktree/crates en `tasks/.claims/NNN.json` o mecanismo equivalente). Si ya está reclamada por otra sesión/agente, no la tomes.
- **Acotar por paquete.** Registrá los crates afectados en el claim para evitar solapamientos entre tareas en paralelo.
- **Usar los recipes.** `just worktree N`, `just claim N`, `just release N`. Validación obligatoria: `just check-worktree` debe pasar.
- **Liberar al entregar.** Al pasar la tarea a `delivered`, liberá el claim y coordiná merge/cleanup según corresponda.
