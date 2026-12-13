---
list-id: 19
icon: 📋
---

# Camcraft — lo que un agente lee antes de tocar código

Plan y documentación: [`docs/README.md`](docs/README.md). Cómo se escribe una tarea:
[`odd/README.md`](odd/README.md). El índice de tareas: [`odd/tasks/INDEX.md`](odd/tasks/INDEX.md).

## Deuda técnica: cuatro clases

Toda deuda se anota en [`odd/debts.md`](odd/debts.md) y se paga en el momento que su clase fija. La
clase se decide por **quién la detecta**, no por su gravedad:

| Clase | Qué es | Cuándo se paga |
|---|---|---|
| 1 | el cambio deja falso algo que **ningún gate ve** | en la misma unidad, antes del commit |
| 2 | mecánico y regenerable, y **un gate lo detecta** | en lote, en una frontera natural (cierre de tramo u ola) |
| 3 | más grande que la unidad | se anota al instante; se paga cuando se pueda (ficha u ola) |
| 4 | **rompe el instrumento** (el gate corre de menos, CI no corre un chequeo, la suite no está verde) | primero, aunque sea ajeno al cambio |

Desempate: lo que no encaja en 1–4 no es deuda, es **alcance**, y merece su ficha antes de tocar código.

Una fila del registro lleva siempre, sin excepción, **id** (`DEBT-NNN`, único, nunca reutilizado),
**clase** (1–4), **qué la produce**, **tamaño estimado**, **evidencia** (`path:line` o un comando
reproducible, con el commit donde se midió), **dónde se paga** (ficha u ola) y **estado**
(`abierta` / `pagada`). Sin esos campos la deuda no está anotada: es invisible.

Un marcador en el código se escribe `TODO(DEBT-NNN): …`, y ese id tiene que existir en el registro.

La política completa, con el porqué medido y los casos que la fijaron:
[`docs/operations/tech-debt.md`](docs/operations/tech-debt.md).
