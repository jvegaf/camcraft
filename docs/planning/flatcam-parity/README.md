---
page-id: 44
title: "Paridad con FlatCAM — índice del set"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Paridad con FlatCAM: índice del set

**Qué es.** Ocho documentos que comparan FlatCAM-Plus 1.3.6 con Camcraft capacidad por capacidad, con
la cita de cada lado, y convierten la distancia medida en un plan ejecutable. Es la entrega de la ficha
[138 — paridad funcional con FlatCAM](../../../odd/tasks/138-flatcam-parity.md).

**La pregunta que responde.** Qué puede hacer FlatCAM que un usuario de Camcraft no puede invocar hoy,
cuánta distancia hay exactamente —medida en filas, no en impresiones— y en qué orden se cierra. No es una
comparación de interfaces: compara la **capacidad observable** del dominio de fabricación (importar,
modelar, generar toolpaths, simular, exportar, automatizar) y, aparte, el **inventario de comandos
invocables**, porque un comando que existe en la topbar de FlatCAM y no en nuestra ribbon sigue siendo
distancia aunque la apariencia de los widgets quede fuera. La presentación —Qt frente a ribbon— no se
compara.

## 1. Método, y la regla que no es obvia

**Cada lado se lee distinto, a propósito.**

- **FlatCAM se lee de su documentación C4** —la que declara qué hace— y se recurre a su código sólo para
  desambiguar una afirmación gruesa del documento. Sus citas van como `flatcam:<ruta>:<línea>`, con la
  ruta relativa a la raíz de su repositorio, `/home/th3g3ntl3man/Code/flatcam`, y se comprueban a mano
  abriendo esa ruta en ese checkout.
- **Camcraft se verifica contra su código** en `730f398`, nunca contra su documentación. La
  documentación propia se cita sólo como intención declarada, jamás como prueba de que algo exista.

**La regla que no es obvia: documentación no es evidencia, y por eso una divergencia doc↔código es un
resultado y no ruido.** Si el código de Camcraft hace algo distinto de lo que su propia página promete,
el set no lo salta ni lo alisa: abre fila `divergente`, le pone id (`DIV-*`, `06` §6) y decide **qué lado
hay que corregir** —documento desfasado, código que incumple una garantía, o dos documentos que se
contradicen—. Esa regla es la que produjo 28 divergencias doc↔código con id estable, y la que obligó a
corregir el C4 de este repositorio con los hallazgos en la mano, en vez de antes de tenerlos. Un lector
que venga buscando «cuánto nos falta» encontrará también «dónde afirmaba de más nuestra propia
documentación».

**La única excepción al método, documentada.** `08` invierte el lado de FlatCAM —inventaría sus comandos
desde su **código**, no desde sus documentos— porque sus cuatro documentos de `app-shell` no nombran un
solo menú ni una sola barra: un inventario hecho con ellos tendría cero filas. No es una grieta del
método, es su hallazgo.

## 2. Por dónde empezar

| Si tienes… | Lee | Qué te llevas |
|---|---|---|
| **Cinco minutos** | [06](06-matriz-de-paridad.md) §1 (veredicto) y §3 (contadores) → [07](07-roadmap-paridad.md) §1.5 | Cuánta paridad hay, cuánta ausencia, cuánta renuncia, y la frase exacta que dice si el objetivo está cumplido. |
| **Una tarde para planificar** | [06](06-matriz-de-paridad.md) §5 (los 53 gaps vivos y las cadenas entre dominios, §5.11) → [07](07-roadmap-paridad.md) §3 (olas, criterio de salida, coste) → [08](08-superficie-de-comandos.md) §5 (registro de comandos) → el documento de dominio que posee la fila | El trabajo ordenado en 34 olas, con la dependencia que lo bloquea y el criterio que lo cierra. |

Nadie necesita leer los ocho seguidos: `06` agrega, `07` secuencia y `08` inventaría; los cinco primeros
son la evidencia y se leen por separado.

## 3. Los ocho documentos

| Documento | Qué responde |
|---|---|
| [01 — Documento, shell y simulación](01-documento-y-espacio.md) | Arranque y ventana, preferencias, ciclo de vida del `.cmc`, capas, visor 2D/3D y simulación: 34 filas y 13 gaps `G-DOC-*`. |
| [02 — Importación de fabricación](02-importacion-de-fabricacion.md) | Gerber RS-274X, Excellon, roles por archivo y ensamblado de tablero, con los números medidos sobre el corpus: 46 filas y 10 gaps `G-IMP-*`. |
| [03 — Geometría y autoría](03-geometria-y-autoria.md) | Geometría, edición, primitivas, booleanos y biblioteca de herramientas: 41 filas, 5 gaps vivos y la mitad de autoría renunciada por decisión de producto. |
| [04 — Toolpaths y CNCJob](04-toolpaths-y-cncjob.md) | Operaciones de mecanizado, `CNCJob`, preprocesadores y orden de trabajo: 32 filas y 20 gaps, el dominio más lejos de la paridad. |
| [05 — Exportación y automatización](05-exportacion-y-automatizacion.md) | Escritores de G-code, SVG, DXF, PDF y proyecto; consola Tcl de FlatCAM frente a `cam-cli`: 37 filas y 12 gaps. |
| [06 — Matriz de paridad](06-matriz-de-paridad.md) | Consolida los cinco registros: veredicto, contadores recalculados, índice de gaps por tema, divergencias doc↔código y colisiones entre documentos. |
| [07 — Roadmap de paridad](07-roadmap-paridad.md) | Las 34 olas que cierran los 74 gaps programados, tramo por tramo, con dependencias, criterio de salida, slices y coste declarado. |
| [08 — Superficie de comandos](08-superficie-de-comandos.md) | Los 154 comandos invocables de FlatCAM contra los de Camcraft, uno por fila con su estado, y los 14 `G-UI-*` vivos que faltan para tenerlos. |

## 4. Las cifras que importan

| Cifra | Valor | Dónde se cuenta |
|---|---:|---|
| Filas de capacidad | 190 | `06` §3 |
| Comandos invocables | 154 | `08` §5 |
| En `paridad` | 57 (35,4 % de las 161 evaluables) | `06` §3 |
| En `parcial` | 32 | `06` §3 |
| En `ausente` | 37 | `06` §3 |
| En `divergente` | 10: 8 doc↔código y 2 divergencias deliberadas | `06` §2, §3 |
| En `sustituido` | 25 | `06` §3 |
| En `fuera-de-alcance` | 29 | `06` §3 |
| Gaps vivos | 53 | `06` §5 |
| Gaps retirados (`retirado (S6)`) | 19, en los dos registros: 11 de capacidad (los 10 de `03` y `G-EXP-09` de `05`, sobre 20 filas renunciadas) y 8 de comando (los `G-UI-*` de `08` §7, sobre 56 filas renunciadas) | `07` §1.4, `06` §3 y §5, `08` §7 |
| Olas del roadmap | 34, que programan 74 gaps | `07` §3.9 |
| Líneas autoradas del roadmap | 8.990–16.230, en 59 slices | `07` §3.9 |

Las columnas de estado suman las filas (57 + 32 + 37 + 10 + 25 + 29 = 190) y ningún contador está
copiado de otro documento: se recalculan.

## 5. Tres consecuencias de producto que no se pueden pasar por alto

**El `.cmc` pierde lo que no entiende.** `load_document` (`src-tauri/crates/cam-store/src/document.rs:171`)
descarta las entradas desconocidas del documento y `save_document`
(`src-tauri/crates/cam-store/src/document.rs:156`) escribe un mapa de extras vacío, así que abrir y
guardar **por los comandos IPC** borra lo que el schema no conoce. No es deuda de paridad: es pérdida de
datos, y por eso el criterio se guarda como gap propio (`G-DOC-10`, `06` §5.1) en vez de diluirse en una
fila de capacidad. Un lector que sólo busque «qué nos falta para igualar a FlatCAM» se lo perdería: la
matriz puede copiar fielmente los cinco registros y aun así no ver esta pérdida.

**La importación lee 48 de los 54 artefactos del corpus, contra 51 de FlatCAM.** Es la única medición de
paridad funcional que el set tiene contra un corpus real, y la sostienen los dos conjuntos de resultados
(`fixtures/`, `02` §3.2). El resto de la distancia se cuenta en filas, no en artefactos: ésta se cuenta en
artefactos y es la que un usuario nota al abrir su carpeta de fabricación.

**El producto es un visor, así que la autoría se renunció por decisión y no por gap.** La decisión de
producto (S6, L4 de la ficha) fijó que la geometría viene del CAD y que la ribbon no lleva autoría: 20
filas de capacidad y 56 de comando pasaron a `fuera-de-alcance` con la razón escrita, y sus 11 gaps de
capacidad y sus 8 `G-UI-*` de comando quedaron `retirado (S6)` conservando el criterio. La consecuencia
de lectura es dura: un `fuera-de-alcance` en `03` **no** significa «no pudimos» ni «falta quien lo
exponga» —`cam-geom` sabe dibujar, mover, unir y recortar, y el shell egui retirado supo ofrecerlo
(ficha 143)—, significa «se decidió no hacerlo». Si S6 se revierte, cada criterio sigue en su fila y
vuelve a contar sin reescribir el set.

## 6. Cómo se mantiene honesto

- **Los contadores se recalculan, no se copian.** `06` §2 documenta el comando que cuenta los estados y
  los gaps vivos sobre los cinco registros, y un cambio de estado en un documento de dominio obliga a
  recontar `06`. Si un número del set y el recálculo no coinciden, gana el recálculo.
- **Un gap retirado conserva su id, su fila y su criterio.** Se ve en la tabla de su dueño y no se cuenta
  en los vivos; así la decisión no se confunde con un hueco y la reversión no exige reconstruir nada.
- **Las citas de FlatCAM se comprueban a mano.** `scripts/check-citations.sh` sólo juzga rutas de este
  árbol y una ruta con esquema no lo es; ni siquiera las de Camcraft prueban que la línea diga lo que la
  frase dice —eso lo verifica una persona—. `scripts/check-docs.sh` sostiene la otra mitad: cada enlace
  relativo de este set resuelve.
