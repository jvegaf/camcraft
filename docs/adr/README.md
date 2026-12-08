---
title: Índice de ADRs
owner: TBD
sources: []
verified: 4b193bf
status: current
---

# Archivos de decisión (ADR)

Un ADR es el registro de **una** decisión de arquitectura ya tomada: el contexto que la fuerza, la
decisión en una frase comprobable en revisión de código, las alternativas que perdieron y por qué, y
las consecuencias —buenas y malas— que acepta. Vive en el repositorio, junto al código que describe, y
no se reescribe cuando el código cambia: si una decisión reemplaza a otra, la vieja queda marcada
`superseded by NNNN`.

Esta página no describe código, así que su `sources` queda vacío: no hay glob que la vuelva obsoleta.

## Cómo se numeran

- Un archivo por decisión, `NNNN-kebab-title.md`, con `NNNN` de cuatro dígitos y el título en
  kebab-case (`0007-formato-del-post-proceso.md`).
- La numeración es **global**, no por área ni por feature: el siguiente número es el mayor que exista
  en `docs/adr/` más uno, y empieza en `0001`.
- El título del archivo dice la decisión, no el área que la contiene; el ADR declara en `Affects` qué
  features o contenedores toca.

La plantilla de cada ADR es la de la skill `architecture-docs`: estado (`proposed`, `accepted`,
`superseded by NNNN`, `deprecated`), fecha, quién decide, qué afecta, y las secciones de contexto,
decisión, alternativas y consecuencias. Un ADR recién escrito queda `proposed` hasta que el owner del
trabajo lo da por decidido; entonces pasa a `accepted`.

## Por qué todavía no hay ninguno

`docs/adr/` contiene solo este índice. Los ADRs se crean con el comando `adr` de la skill
`architecture-docs`, a partir de una decisión que alguien tomó y puede contar; **nunca se inventan
retroactivamente** a partir del código. Es la misma regla de este árbol de documentación: sin
material no se crea archivo, y una decisión reconstruida por deducción no es una decisión registrada.
Lo deducido del código se marca `> Inferred: …` en el documento que lo describe, no aquí.

> Inferred: que la numeración sea global y no por área sigue la estructura de la skill
> (`references/structure.md`), no un ADR de este repositorio; ninguna decisión local la fija todavía.

## Índice

| ADR | Estado | Decisión | Afecta |
|---|---|---|---|
| — | — | sin ADRs todavía | — |

Cuando exista el primero, su fila entra aquí y su enlace se añade a la sección de decisiones de
[el mapa de la documentación](../README.md).
