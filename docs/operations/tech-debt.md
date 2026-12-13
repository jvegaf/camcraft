---
title: Deuda técnica por clase
owner: TBD
sources:
  - odd/debts.md
  - AGENTS.md
  - scripts/check.sh
  - package.json
  - biome.json
  - justfile
  - .github/workflows/ci.yml
  - fixtures/corpus/
  - odd/tasks/141-tramo1-importacion.md
verified: 08ee286
status: current
---

# Deuda técnica: cuatro clases y cuándo se paga cada una

Una deuda técnica es trabajo que se decidió no hacer ahora. Decidirlo no es el problema; el problema
es **cuándo** se paga, porque pagar todo en el momento cuesta casi lo mismo que no pagar nada. El
tramo 1 midió ese costo con una cifra: re-anclar a mano las citas `path:line` costó tres turnos de
writer para reescribir números que el cambio siguiente volvía a mover, y una sola ola movió 75 anclas
en 13 páginas (`odd/tasks/141-tramo1-importacion.md:121`). De ahí sale la distinción que ordena esta
página: una deuda es **barata cuando el instrumento la detecta** y cara cuando es muda.

El registro vive en [`../../odd/debts.md`](../../odd/debts.md). El resumen que un agente lee al
entrar, en [`../../AGENTS.md`](../../AGENTS.md).

## Las cuatro clases

| Clase | Qué es                                                                                                                                                               | Cuándo se paga                                              | Por qué ese momento                                                                                               |
| ----- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| **1** | el cambio deja falso algo que **ningún gate ve** — un comentario que miente, una página que describe lo que ya no es, un test que ya no prueba lo que su nombre dice | en la misma unidad, antes del commit                        | nada lo va a detectar después: o se arregla con el contexto todavía en la mano, o queda escrito como verdad falsa |
| **2** | mecánico y regenerable, y **un gate lo detecta** — formato, imports, tablas desalineadas, anclas movidas                                                             | en lote, en una frontera natural (cierre de tramo u ola)    | el gate guarda la verdad por vos; pagarlo en el momento es reescribir dígitos que el próximo cambio mueve         |
| **3** | más grande que la unidad — un fixture que falta, una tolerancia que hay que re-medir en otro host, un refactor de dos capas                                          | se anota al instante y se paga cuando se pueda: ficha u ola | meterlo en la unidad la vuelve irrevisable; omitirlo la vuelve invisible                                          |
| **4** | **rompe el instrumento** — el gate local corre media suite, CI no corre un chequeo, dos tests rojos que hacen que «la suite está verde» sea una frase prohibida      | primero, aunque sea ajeno al cambio                         | todo lo que se verifique con ese instrumento sale con un verde que no lo es                                       |

Un caso concreto de clase 4, y por qué existe la clase: el paso de Rust del gate local ejecutaba
`cargo test --manifest-path src-tauri/Cargo.toml`, sin `--workspace`, así que nunca corría los tests de
las crates miembro y varios verdes salieron de una suite incompleta: 2 binarios de test y 128 tests de
donde el workspace tenía 141 objetivos y 1478 tests. Se pagó en la ficha 144 (T1) y hoy el paso corre
`cargo test --workspace` (`scripts/check.sh:57`). El defecto no estaba en el código que se estaba
verificando: estaba en el verificador.

## El desempate

La pregunta no es «¿es grave?» ni «¿es grande?», sino **quién lo detecta**:

1. **¿Un gate lo ve hoy? No** → clase 1. Se paga ahora, porque mañana no hay nada que lo diga.
2. **Sí lo ve, y se arregla con un comando** → clase 2. Se paga en el lote.
3. **Sí lo ve, pero arreglarlo no cabe en la unidad** → clase 3. Se anota y se paga aparte.
4. **El defecto está en el instrumento mismo** → clase 4, y va antes que las otras tres: mientras el
   instrumento mienta, lo que mide no vale, incluido el verde de la unidad en curso.

Lo que no encaja en 1–4 **no es deuda: es alcance**. Merece su ficha antes de tocar código, porque una
deuda se paga con trabajo ya decidido y el alcance necesita una decisión nueva.

## Cómo se ve hoy en este repositorio

El registro arranca con cinco filas, y cuatro eran clase 4 por la misma razón: había instrumentos que
mentían en silencio. Dos gates corrían de menos —el paso de Rust del gate local, que no corría el
workspace, y biome, que CI no corría en ningún job— y los dos se pagaron en la ficha 144: hoy
`scripts/check.sh:57` corre `cargo test --workspace`, y el job `frontend` de CI corre `pnpm lint`
(`.github/workflows/ci.yml:248-249`). Una receta del `justfile` sigue pasando `--exclude` de dos crates
que ya no existen y hace avisar a `cargo` mientras el comando sale 0 (`DEBT-005`), y los dos tests rojos
de `cam-ui` dejaron de existir cuando la crate se retiró (`DEBT-003`, pagada); falta el
artefacto `%ADD10P` que cierra el tercer inciso de `G-IMP-01`, que es clase 3 porque el corpus necesita
un artefacto y un baseline medidos en otro host. Las filas, con su medición y el commit donde se midió,
están en el registro: el registro es la fuente de verdad y esta página no las repite, para que no haya
dos números que se desincronicen.

## Por qué el linter no mira el markdown

`pnpm lint` es `biome check .`, y el formateador de markdown de biome es incompatible con la convención
de esta documentación. Sobre una página con frontmatter YAML lo convierte en lista suelta —`title`,
`owner`, `sources`, `verified` y `status` dejan de ser un mapeo— y realinea cada tabla a columnas de
ancho fijo. La convención manda, así que `biome.json` lo saca de su alcance con una regla de tipo de
archivo, `!**/*.md` (`biome.json:14`), en vez de doblar las páginas al gusto del formateador: la trampa
medida en la ficha 144 (L3) es que `biome format --write` sobre `docs/` no formatea, rompe los
frontmatters.

La exclusión es por tipo y no por carpeta por una razón medida: los diagnósticos de markdown del árbol
son todos `format` —ninguno es `lint`, así que excluirlos no esconde un defecto de código— y el mismo
formateador realinea las tablas de `docs/`, de `odd/` y las del README de los benches de `cam-geom`, que
no está en ninguna de las dos. Una regla por carpeta dejaba ese tercero rojo y volvía a abrir la misma
trampa en el próximo README con tablas.

`.gentle-graph/` queda fuera por la otra razón (`biome.json:21`): es un artefacto generado —un
`index.json` de 2,1 MiB y un `profile.json` de una línea— que hoy sólo ignora el gitignore global de una
máquina, así que estaba en el alcance de un `pnpm lint` local y en el de ningún job de CI. Un árbol que
sólo puede estar rojo en la máquina de alguien no dice nada del código.

## Cómo se anota

Toda deuda entra a [`../../odd/debts.md`](../../odd/debts.md) con **id estable**, **clase**, **qué la
produce**, **tamaño estimado**, **evidencia** (`path:line` o un comando reproducible, con el commit
donde se midió), **dónde se paga** (ficha u ola) y **estado**. Los ids son `DEBT-` y tres dígitos, se
asignan en orden y no se reutilizan ni se renumeran nunca, igual que el número de una ficha.

Un marcador de deuda en el código se escribe nombrando su id: `TODO(DEBT-003): …`. Ese id es lo que
ata el marcador a su fila, y es lo que hace que el registro sea verificable en vez de una lista de
deseos.

**Una deuda sin esos campos no está anotada.** No es una deuda pendiente: es una deuda invisible, y es
exactamente lo que esta política existe para impedir.

Una fila no se borra al pagarse: pasa a `pagada` y se queda, porque el registro también es la historia
de lo que se decidió no hacer y cuándo se hizo.

## El gate

La ficha [`142`](../../odd/tasks/142-debt-policy-gate.md) (T2) agrega `scripts/check-debts.sh` y lo
cablea en `scripts/check.sh` y en CI. Falla cuando aparece un marcador `TODO`/`FIXME`/`XXX`/`HACK` en
un archivo rastreado sin una fila que ese marcador nombre por id, cuando una fila del registro no
tiene sus siete campos o repite id, y cuando una fila marcada `pagada` conserva su marcador en el
árbol. Un gate sin prueba es una opinión con `exit 1`, así que T2 trae además sus propios casos en
`scripts/tests/`.
