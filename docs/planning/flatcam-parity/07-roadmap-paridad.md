---
page-id: 42
title: "Roadmap de paridad con FlatCAM"
owner: TBD
sources: []
verified: 730f398
status: current
---

# Roadmap de paridad con FlatCAM

Convierte la distancia medida en [06-matriz-de-paridad.md](06-matriz-de-paridad.md) (§1 veredicto,
§3 contadores, §5 los 53 gaps vivos y los 11 retirados, §5.11 las cadenas entre dominios) y la
superficie de comandos inventariada en [08-superficie-de-comandos.md](08-superficie-de-comandos.md)
(§5 el registro de 154 comandos, §6 lo que no se copia, §7 los 14 `G-UI-*` vivos, §8 las seis
preguntas ya respondidas) en un plan ejecutable por alguien que no escribió esta comparativa. No
reclasifica ninguna capacidad: toma los estados de `06` tal como están y sólo los ordena en el tiempo.

**Este es el roadmap de un visor, y eso cambió el plan, no sólo su orden.** La decisión de producto S6
(L4 de `odd/tasks/138-flatcam-parity.md`) fijó que la geometría viene del CAD, que la ribbon no lleva
autoría, que el origen de trabajo sale siempre del tablero, que la doble cara se alinea en el taller, y
que la calculadora de V-bit y las ventanas de distribución se construyen. La versión anterior de esta
página se escribió antes de esa decisión y tenía un tramo entero —«Geometría y autoría», ocho olas— que
ya no existe: sus 11 gaps están `retirado (S6)`, sus 56 filas de comando están `fuera-de-alcance` y
ninguna aparece en §3. Lo que S6 añade —calculadora y ventanas— tiene muro propio en el tramo 6.

**Qué es una «ola».** La unidad de trabajo que una persona puede revisar de una vez: un objetivo, los
gaps que cierra, el criterio que la cierra, y un coste declarado. Una ola de más de ~400 líneas
autoradas se entrega en *slices* de ≤400 líneas, cada uno su propia PR, y esta página dice cuántos
lleva cada una. El techo de ~400 líneas no es una preferencia de estilo: es la convención que el
repositorio ya usa para un slice revisable (`docs/planning/ROADMAP_CAMCRAFT.md:40`).

**La regla de estimación, que es una estimación y no una medición.** Cada gap trae su `Tamaño` (S/M/L)
de su documento de origen. Esta página lo traduce con una escala declarada: **S = 60–120 líneas
autoradas, M = 150–300, L = 350–450**, contando código, tests y la corrección de documentación que el
propio cambio obliga (la ayuda y las páginas que describen el comportamiento tocado). El número de
slices de una ola es **el techo de su extremo superior dividido por 400**, con mínimo uno: una ola de
330–660 líneas declara 2. Ninguna cifra de coste de esta página está medida; las que sí lo están son
las de §3 y §4 de `06`, que son conteos de filas, y las de §7, que son conteos de instrumentos.

---

## 1. Qué significa «llegar a paridad»

### 1.1 El universo, contado

Dos registros, y son de naturaleza distinta:

| Registro | Filas | Fuente | Qué mide cada fila |
|---|---:|---|---|
| Capacidades | 190 | `06` §3 y §4 | «existe código de Camcraft que hace lo que el documento de FlatCAM declara» |
| Comandos invocables | 154 | `08` §5 | «un usuario puede invocar esto» |

Total: **344 filas**. Ninguna ola de este roadmap puede cerrar una fila que no esté en uno de los dos.

### 1.2 Qué está ya en la línea de llegada

**Capacidades (190).** 57 en `paridad`, 25 en `sustituido` y 29 en `fuera-de-alcance`: **111 filas ya
cumplen**. Las 25 `sustituido` cumplen porque otro mecanismo nombrado hace el trabajo (`cam-cli` en vez
de consola Tcl, referencia por `tool_id` en vez de copia de herramienta, entidad nativa en vez de
polígono). De las 29 `fuera-de-alcance`, 4 son rechazos por D1 o una decisión anterior (C-DOC-07,
C-DOC-11, C-DOC-19, C-EXP-20), 5 son delegaciones a otro documento del set —todas con fila en su dueño
(`06` §7 C-2)— y **20 son la renuncia de S6**: 19 en `03` y C-EXP-25 en `05`.

**Comandos (154).** 7 en `paridad`, 24 en `sustituido` y 65 en `fuera-de-alcance`: **96 filas ya
cumplen**. De las 65, **56 son la renuncia de S6** —la autoría geométrica, la creación de geometría, el
tecleo de taladros y ranuras, los tres editores modales, el origen de trabajo, la doble cara y el
alineado— y 9 son artefactos de la shell de FlatCAM que D1 rechaza (`08` §6).

### 1.3 El trabajo que queda, contado

**Capacidades: 79 filas de trabajo** (27 `parcial` + 46 `ausente` + 6 `divergente`). De ellas:

- **2 son divergencia deliberada** frente a FlatCAM, razonada en `02` §5.2 y §5.3: C-IMP-20 y
  C-IMP-37. Cuentan como decididas por escrito y no se programan. Quedan **77**.
- De esas 77, **4 son divergencias docs↔código** (`06` §2): 3 son deuda de documentación y una
  —C-EXP-01 (DIV-DOC-1)— es un defecto del código. Se cierran corrigiendo la frase
  o el código que nombra `06` §6, no con una ola: tres arrastran además un gap propio (`G-IMP-07`,
  `G-DOC-10` y `G-EXP-14`). Son el inciso (d) de §1.5.
- Las **73 filas `parcial`/`ausente`** restantes se reparten así: **6 están renunciadas** por una decisión
  escrita (§8.2), **11 no tienen gap entero** (§8.3 y §8.4: 8 sin gap y 3 con gap parcial) y **56 son el
  sujeto de alguno de los 53 gaps vivos** de capacidad. No hay biyección entre gaps y filas y esta página
  no la inventa: un gap puede cerrar varias filas y una fila puede necesitar dos gaps.

**Comandos: 58 filas de trabajo** (13 `parcial` + 45 `ausente`), repartidas por la columna `Propuesta`
de `08` §5, que **ya no es del redactor donde S6 habló**:

| Propuesta | Filas | De trabajo | Qué hace este roadmap |
|---|---:|---:|---|
| `imprescindible` | 27 | 14 | **Construir.** Las 14 cierran con gaps programados aquí: 12 por flecha a un gap (`G-IMP-02`, `G-UI-03`, `G-UI-12`, `G-UI-13`, `G-UI-14`, `G-UI-15`, `G-UI-16`, `G-UI-17`, `G-UI-18`, `G-UI-22`) y 2 (`New Project`, `Exit`) por `G-DOC-03` y `G-DOC-01` |
| `deseable` | 33 | 28 | **Condicional a la puerta B.** 7 las cierran los `G-UI-*` vivos y 21 apuntan a un gap de capacidad ya programado |
| `descartar` | 94 | 16 | **Excluido mientras el humano no revierta esa propuesta.** 65 son ya `fuera-de-alcance` (S6 o D1) y 13 están `sustituido`; las 16 `ausente` están en §8.5 |

### 1.4 Lo que S6 renuncia, y no se programa

| Registro | Renunciado | Cómo se ve en el set |
|---|---:|---|
| Capacidades | 20 filas + 11 gaps | 19 filas de `03` y C-EXP-25 en `05`; los 10 gaps de `03` y `G-EXP-09` en `05` llevan `retirado (S6)` con su criterio conservado |
| Comandos | 56 filas + 8 gaps | `fuera-de-alcance` con `Propuesta: descartar` en `08` §5; 8 `G-UI-*` con `retirado (S6)` en `08` §7 |

Nada de eso aparece en §3 como trabajo programado. Está nombrado una sola vez en §8.1, con la razón.

### 1.5 La frase que dice si el objetivo está cumplido

> **La similitud funcional con FlatCAM está alcanzada cuando, recontando `06` §4, `06` §5 y `08` §5 con
> sus propios comandos: (a) los 53 gaps vivos de capacidad y los 14 `G-UI-*` vivos de superficie están
> cerrados; (b) las 11 filas de §8.3 y §8.4 —las que ningún gap reclama y ninguna decisión renuncia—
> tienen ficha propia con criterio o una decisión escrita que las renuncie; (c) de las 190 filas de
> `06` §4 no queda ninguna en `parcial` ni en `ausente` salvo las 6 de §8.2; (d) las 6 filas
> `divergente` están cada una corregida o razonada por escrito; y (e) de las 27 filas
> `imprescindible` de `08` §5 no queda ninguna en `parcial` ni en `ausente`.**

Es comprobable sin juicio de valor y sin leer esta página, porque los recuentos ya existen: el comando
de `06` §2 cuenta estados por documento, y `08` §5 se cuenta igual sobre su columna `Estado`.

**Lo que no es la línea de llegada.** No es «190 de 190 en `paridad`»: D1 rechaza 4 filas, 5 están
delegadas, 20 las renunció S6 y 25 están cubiertas por otro mecanismo. Tampoco es «los 67 gaps
cerrados»: cerrarlos deja en pie las 11 filas de §8.3 y §8.4, y por eso el inciso (b) está en la frase y
no en una nota al pie. La condición (c) es la que impide que «cerramos todos los gaps» se lea como
«llegamos»: un gap cerrado no es una fila cerrada.

### 1.6 El hueco entre los gaps y las filas, dicho en números

Los 67 gaps (53 + 14) no cubren las 73 filas `parcial`/`ausente` de capacidad:

- **17 filas** no tienen gap entero (§8.2, §8.3 y §8.4): 14 sin gap alguno y 3 cubiertas sólo en parte
  por un gap existente. De esas 17, **6 están renunciadas** con una decisión escrita y **11 siguen vivas**
  —8 límites conocidos y 3 parciales—.
- Las **56 restantes** son el sujeto de alguno de los 53 gaps vivos, y por eso el inciso (a) de §1.5 y
  este párrafo se cuentan distinto: 67 gaps no son 56 filas.
- Consecuencia honesta: aun cerrando los 67 gaps, esas 11 filas seguirían fuera de la línea de llegada.
  El inciso (b) de §1.5 las nombra para que no se pierdan, y §8 dice de cada una por qué no hay hoy
  criterio que la cierre: **este roadmap no inventa gaps**; abrir ficha propia es una decisión, no una
  ola.

---

## 2. Principios de orden

Los siete criterios con los que se secuenció. Se pueden discutir; lo que no se puede es ignorarlos y
seguir esperando que el orden funcione.

1. **La dependencia manda sobre el recuento.** Un gap pequeño que desbloquea cinco no va después de los
   cinco. Por eso `G-IMP-02` (M) va antes que `G-IMP-07` (M) aunque el segundo sea el que salva la capa
   de taladro, `G-IMP-06` (M) va antes que `G-EXP-14` (L), y `G-DOC-01` (S) va antes que `G-DOC-08`,
   `G-DOC-09` y `G-DOC-13`. Las cadenas son las de `06` §5.11, no una intuición de esta página.
2. **Una ola que no se puede verificar no se cierra.** El criterio de salida de cada ola es el criterio
   que su documento ya declaró verificable, copiado. Si al ejecutar aparece que un criterio no se puede
   comprobar con lo que hay en el árbol, la ola no se cierra: se abre ficha para el instrumento. Es la
   misma regla que el roadmap del producto ya aplica («el oráculo antes que la operación»,
   `docs/planning/ROADMAP_CAMCRAFT.md:30`).
3. **Nada aguas abajo de un upstream roto.** La importación es la puerta: todo lo que se mide después
   —áreas contra FlatCAM, conteos de moves, estado del corpus— se mide sobre lo que entró. Un tablero
   que pierde sus capas internas o sus taladros hace que la paridad de toolpaths se mida sobre otro
   tablero. Por eso el tramo 1 entero va antes del tramo 3.
4. **El trabajo por ola está acotado a propósito.** ~400 líneas autoradas por slice no es una meta
   estética: por encima de eso la revisión se convierte en «parece razonable» y deja de detectar el
   error. Una ola que no cabe se parte y se dice cuántos slices lleva.
5. **Lo que se puede medir se mide contra el instrumento que ya existe.** Corpus, goldens de paridad y
   baseline de FlatCAM van primero (`scripts/parity/`, `scripts/baseline/`, §7), no al final.
6. **Lo que se descarta se escribe.** Un `descartar` sin razón es una capacidad perdida en silencio. Cada
   exclusión de §8 lleva el token o la sección que la sostiene.
7. **El roadmap no reclasifica.** Si una clasificación de `06` parece equivocada, se dice en el informe
   y se deja la fila como está; cambiar el plan para que cuadre con la intuición es cómo se pierde la
   trazabilidad de los 190 estados. Las filas que S6 dejó mal clasificadas a juicio de este roadmap
   están en §8.3 con la clasificación que tienen, no con la que deberían tener.

---

## 3. Olas

34 olas en 8 tramos, ordenadas por dependencia real. Cada ola declara su coste; los totales están en
§3.9. Ninguna ola programa un gap `retirado (S6)` ni una capacidad que S6 renunció.

### 3.1 Tramo 0 — El instrumento y lo que se pierde

#### O1 — El oráculo de operaciones contra el baseline

**Objetivo.** Que una divergencia de la operación contra FlatCAM tenga nombre antes de tocar una
operación.

- **Gaps.** `G-JOB-18` (M). Riesgo Task Size: item 6.
- **Salida.** `G-JOB-18` — Los seis boards del corpus comparan `moves`, `cut_moves`, `travel_moves` y `path_mm` de aislamiento y taladrado contra `fixtures/baseline/*.json`, y una divergencia nombra board, operación y métrica.
- **Depende de.** Nada. Los goldens están commiteados (`fixtures/baseline/kicad-2l-simple.json:1`), así
  que no necesita el entorno de FlatCAM para correr.
- **Desbloquea.** Que las salidas de `G-IMP-01`, `G-IMP-03` y `G-IMP-10` (que se miden «como FlatCAM
  mide») y las del tramo 3 tengan contra qué compararse. `06` §5.10 lo dice: es el único gap cuya
  ausencia debilita a todos los demás.
- **Coste.** 150–300 líneas; 1 slice.

#### O2 — El `.cmc` deja de perder lo que no entiende

**Objetivo.** Que abrir y guardar no borre las entradas del ZIP que este build no interpreta.

- **Gaps.** `G-DOC-10` (S). Riesgo Task Size: item 1 (escribe datos del usuario).
- **Salida.** `G-DOC-10` — Abrir un `.cmc`, añadirle una entrada extra al ZIP, abrirlo y guardarlo desde la ventana conserva esa entrada byte a byte; el test parte de un archivo con `assets/logo.png` y compara los bytes después del ciclo completo por los comandos IPC.
- **Depende de.** Nada. Es independiente de O1 y se puede empezar el mismo día.
- **Desbloquea.** Nada aguas abajo, y por eso mismo va primero: es el único gap del set que es pérdida de
  datos del usuario y no deuda de paridad (`06` §6, DIV-DOC-1; el `extras` vacío está en
  `src-tauri/crates/cam-store/src/document.rs:156`). Corregir de paso la garantía falsa de
  `docs/features/document-workspace/data.md:43` es parte de la ola, no una ola aparte.
- **Coste.** 60–120 líneas; 1 slice.

### 3.2 Tramo 1 — La puerta: importación

#### O3 — Entrada documental y dialectos de cabecera

**Objetivo.** Que un archivo suelto entre sin pasar por la carpeta y que las cabeceras que el mundo
escribe no rechacen la capa.

- **Gaps.** `G-IMP-02` (M) · `G-IMP-08` (S) · `G-IMP-01` (S). Riesgo Task Size: item 3.
- **Salida.**
  - `G-IMP-02` — Un comando acepta `fixtures/corpus/kicad-2l-simple/drill.drl` suelto y produce una capa `drill` con 3 herramientas y 88 agujeros, y `mask-top.gbr` suelto produce 126 contornos con rol `mask`/`top`.
  - `G-IMP-08` — Los cinco dialectos importan sin error de línea y sin `Skipped`; uno de ellos con geometría idéntica a la de FlatCAM (ε 1e-3).
  - `G-IMP-01` — Un archivo que declara `%ADD10P,…*%` y sólo hace flashes con `D10` importa (`parsed`), no aparece en `warnings`, y su `contour_area_mm2` cae dentro de 1e-3 relativo del de FlatCAM para el mismo archivo.
- **Depende de.** Nada. Es la raíz de la cadena `G-IMP-02 → G-IMP-07` (`06` §5.11).
- **Desbloquea.** O6 (`G-IMP-07`), y las dos filas `imprescindible` «Open Gerber» y «Open Excellon» de
  `08` §5.1, que hoy no tienen comando.
- **Coste.** 270–540 líneas; 2 slices.

#### O4 — Excellon sin cabecera y supresión de ceros

**Objetivo.** Que el dialecto de taladro que no declara su formato importe con la misma caja que
FlatCAM.

- **Gaps.** `G-IMP-09` (S) · `G-IMP-10` (M) · `G-IMP-03` (S). Riesgo Task Size: item 3; `G-IMP-09`,
  además, item 6.
- **Salida.**
  - `G-IMP-09` — Un archivo sin cabecera con `T01C0.8` en el cuerpo importa 1 herramienta y sus agujeros, y un `R3` produce los 3 agujeros declarados, en las posiciones del archivo.
  - `G-IMP-10` — Un archivo `INCH,LZ` con coordenadas enteras importa con la misma caja de taladro (mm, 4 decimales) que FlatCAM para ese archivo, sin mover ningún agujero.
  - `G-IMP-03` — `kicad-4l-pours/top` y `kicad-large-pours/bottom` dejan de estar `refused` y su área queda dentro de 1e-3 relativo de la que FlatCAM mide para cada una (533 y 266 anillos de su lado).
- **Depende de.** Nada; `G-IMP-10` según `06` §5.5 depende de `cam-excellon`.
- **Desbloquea.** Que el corpus deje de tener artefactos `refused` por cabecera y que el recuento de
  `parity.json` sea comparable con el baseline.
- **Coste.** 270–540 líneas; 2 slices.

#### O5 — Cobre interno y tabla de aperturas en el documento

**Objetivo.** Que un tablero de más de dos capas conserve sus capas internas y que la tabla de aperturas
llegue al documento importado.

- **Gaps.** `G-IMP-05` (M) · `G-IMP-06` (M). Riesgo Task Size: item 3.
- **Salida.**
  - `G-IMP-05` — `import_folder` sobre `fixtures/corpus/kicad-4l-pours` produce una capa por artefacto con rol propio para `inner1` e `inner2`, y `unrecognized` queda vacío.
  - `G-IMP-06` — El documento importado de `kicad-2l-simple/top` expone sus aperturas con tipo y medidas, sin ninguna que no haya producido geometría, y `Document::validate` lo acepta.
- **Depende de.** Nada declarado; `G-IMP-05` toca `LayerRole` y `G-IMP-06` toca `cam-model`.
- **Desbloquea.** O29 (`G-EXP-14`) por la cadena `G-IMP-06 → G-EXP-14` de `06` §5.11.
- **Coste.** 300–600 líneas; 2 slices.

#### O6 — El núcleo booleano y el taladro en Gerber

**Objetivo.** Que los 16 artefactos que FlatCAM lee y aquí se rechazan al componer la imagen entren, y
que un Gerber de taladro no se detecte para perderse.

- **Gaps.** `G-IMP-04` (L) · `G-IMP-07` (M). Riesgo Task Size: item 3; `G-IMP-07`, además, item 6.
- **Salida.**
  - `G-IMP-04` — Los 16 artefactos pasan a `parsed`, y las 25 capas Gerber que ya lo estaban no mueven un solo `points`.
  - `G-IMP-07` — Un archivo Gerber de taladro importa con el mismo número de agujeros que su equivalente Excellon, o se rechaza nombrando el constructo que no se puede leer (nunca con «reconocido pero sin geometría»).
- **Depende de.** O3 para `G-IMP-07` (cadena `G-IMP-02 → G-IMP-07`). `G-IMP-04` depende del núcleo
  booleano (`cam-geom/src/boolean.rs`), que es código compartido con consumidores no pedidos.
- **Desbloquea.** El cierre de la puerta: con O3–O6 cerradas, el corpus entra entero o con una negativa
  nombrada, y las mediciones del tramo 3 se hacen sobre el tablero real.
- **Coste.** 500–750 líneas; 2 slices.

### 3.3 Tramo 2 — La superficie del visor

S6 puso el confort del visor **al principio de la superficie de trabajo**: es barato, se usa a diario y
no depende de nada. Va antes que el ciclo del documento, no antes de la puerta de importación (principio
3), y no comparte ola con la autoría porque la autoría ya no existe.

#### O7 — Encuadrar, zoom con paso y salto a coordenada

**Objetivo.** Que encuadrar sea un comando y que el zoom tenga paso fijo.

- **Gaps.** `G-UI-12` (S) · `G-UI-13` (S) · `G-UI-07` (S). Riesgo Task Size: ninguno.
- **Salida.**
  - `G-UI-12` — Encuadrar con el tablero en 100×80 deja sus bordes dentro del lienzo con 24 px de margen y la misma escala en ambos ejes.
  - `G-UI-13` — Cada pulsación multiplica la escala por 1,5 y el encuadre se mantiene; veinte pulsaciones no cruzan el límite de 0,05–500 px/mm.
  - `G-UI-07` — Teclear (30, 40) deja ese punto en el centro del lienzo con el zoom intacto y un valor no numérico se rechaza sin mover la vista.
- **Depende de.** Nada. `fitToBounds` ya existe en la vista 2D.
- **Desbloquea.** Que `G-EXP-03` (O24) guarde un encuadre reproducible en vez del zoom en que quedó la
  ventana, y las tres filas `imprescindible` `Zoom Fit` y `Zoom In/Out` de `08` §5.4.
- **Coste.** 180–360 líneas; 1 slice.

#### O8 — Visibilidad global, paneles, HUD y pantalla completa

**Objetivo.** Que las capas se puedan mostrar de una vez, que los paneles se plieguen, que el HUD se
pueda ocultar y que la ventana se pueda poner a pantalla completa.

- **Gaps.** `G-UI-11` (S) · `G-UI-16` (S) · `G-UI-15` (M) · `G-UI-14` (S). Riesgo Task Size: ninguno.
- **Salida.**
  - `G-UI-11` — Con tres capas, «mostrar todas» deja `visible: true` en las tres y el lienzo dibuja tres contornos; «ocultar todas» deja el lienzo con la rejilla y ningún contorno.
  - `G-UI-16` — Ocultar el HUD lo retira y el lienzo conserva su encuadre; mostrarlo lo devuelve con las mismas coordenadas que antes.
  - `G-UI-15` — Ocultar el browser deja el lienzo con el ancho liberado y el botón vuelve a mostrarlo; ocultar los dos paneles no deja ninguna zona muerta sobre el dibujo.
  - `G-UI-14` — El comando entra y sale de pantalla completa y la ribbon y el lienzo siguen ocupando el alto disponible; el estado no se escribe en el documento.
- **Depende de.** Nada.
- **Desbloquea.** Las cuatro filas `imprescindible` de `08` §5.4 (`Enable all`, `Toggle Plot Area`,
  `Toggle Project/Properties/Tool`, `Toggle HUD`, `Toggle FullScreen`) sin crear brecha propia.
- **Coste.** 330–660 líneas; 2 slices.

#### O9 — El lienzo sabe qué se está tocando, y se puede medir

**Objetivo.** Que el lienzo resuelva hover y selección, que se pueda medir una distancia y que se pueda
seleccionar todo.

- **Gaps.** `G-DOC-05` (M) · `G-UI-19` (M) · `G-UI-08` (S). Riesgo Task Size: ninguno.
- **Salida.**
  - `G-DOC-05` — Un clic sobre un contorno selecciona su capa y su entidad, la fila correspondiente del browser queda seleccionada y un clic en vacío limpia la selección; un test de `boardView` sobre una coordenada conocida devuelve el id esperado y otro sobre el hueco devuelve ninguno.
  - `G-UI-19` — Dos clics sobre el lienzo dan la distancia en mm con la misma cifra que el HUD para las mismas coordenadas, y `Esc` cancela sin dejar trazo.
  - `G-UI-08` — `Ctrl+A` selecciona todas las capas visibles y `Esc` o el botón de vaciar deja el panel sin selección; con el documento vacío ambas responden sin error.
- **Depende de.** Nada declarado. `G-UI-19` declara `C-DOC-26 (picking)` en `08` §7, que es el mismo
  trabajo que `G-DOC-05`; la dependencia es real aunque `G-UI-08` no la declare, y decirlo es parte de
  la ola.
- **Desbloquea.** O14 (`G-UI-03` necesita una selección sobre la que operar) y las dos filas `Select` de
  `08` §5.9 y §5.8, que apuntan aquí.
- **Coste.** 360–720 líneas; 2 slices.

#### O10 — Ciclo del documento y capas con identidad

**Objetivo.** Que el documento tenga versión en sus preferencias, se pueda crear vacío y una capa se
pueda renombrar.

- **Gaps.** `G-DOC-01` (S) · `G-DOC-03` (S) · `G-DOC-06` (S). Riesgo Task Size: item 1 (`G-DOC-01`).
- **Salida.**
  - `G-DOC-01` — Cerrar la ventana y relanzar la app restaura tamaño, posición y tema; el archivo de preferencias lleva una etiqueta de versión y una desconocida se rechaza con código propio en vez de ignorarse. Test: un `settings.json` con `version: 99` hace que `get_settings` responda el código de versión y la UI arranca con los valores por defecto.
  - `G-DOC-03` — Un comando de la ventana instala un documento sin capas ni toolpaths con un stock de dimensiones positivas; después, `document_status` da `dirty: false`, `path: null`, `layerCount: 0` y `board_geometry` da `layers: []` con `bounds: null`.
  - `G-DOC-06` — Un comando de renombrado cambia `Layer.name` como paso de historial; `cam_context` devuelve el `effectiveName` nuevo, renombrar a un nombre repetido devuelve `DuplicateLayerName` y no escribe nada, y un deshacer restaura el nombre anterior.
- **Depende de.** Nada. Es la raíz de la cadena `G-DOC-01 → G-DOC-08, G-DOC-09, G-DOC-13` (`06` §5.11).
- **Desbloquea.** O11 (`G-DOC-04` depende de `G-DOC-03`), O12 (los tres gaps dependen de `G-DOC-01`), O28
  (el archivo de preferencias versionado), y las filas `imprescindible` `New Project` y `Exit` de `08`.
- **Coste.** 180–360 líneas; 1 slice.

#### O11 — Autoguardado, aviso antes de descartar y propiedades de capa

**Objetivo.** Que un documento sucio no se sustituya sin respuesta y que una capa tenga formulario.

- **Gaps.** `G-DOC-04` (M) · `G-DOC-07` (M). Riesgo Task Size: item 1 (`G-DOC-04`).
- **Salida.**
  - `G-DOC-04` — Con `dirty: true`, `open_document`, `open_board_sources` y el nuevo documento vacío no sustituyen el documento sin una respuesta explícita; con autoguardado activo, un documento con ruta se escribe en disco sin intervención y un fallo de escritura no trunca el archivo previo.
  - `G-DOC-07` — Seleccionar una capa en el browser abre un formulario con al menos `role`, `side`, `color` y `visible` leídos de `cam_context`, y cada campo escribible tiene su comando con su test de rechazo.
- **Depende de.** O10 (`G-DOC-04` depende de `G-DOC-03`; `G-DOC-07` de `G-DOC-06`).
- **Desbloquea.** Nada declarado. `G-DOC-04` es el único gap del autoguardado (`06` §5.1, C-4): no se
  cuenta otra vez.
- **Coste.** 300–600 líneas; 2 slices.

#### O12 — Rejilla, snapping, unidades e idioma

**Objetivo.** Que la rejilla y el ajuste sean preferencias de verdad, que la interfaz pueda estar en
pulgadas y en español.

- **Gaps.** `G-DOC-08` (M) · `G-DOC-09` (M) · `G-DOC-13` (M). Riesgo Task Size: ninguno.
- **Salida.**
  - `G-DOC-08` — Los ajustes declaran `gridX`, `gridY`, `snapMax` y `workspace`; con `gridX: 0.5` la rejilla menor mide 0,5 mm en un test de `gridStep` y con `snapMax: 0.05` un punto a 0,03 mm de la rejilla se ajusta mientras uno a 0,07 mm no; con `workspace: "A4"` el lienzo dibuja el rectángulo de la página.
  - `G-DOC-09` — Con `units: "in"` y `unitsPrecision: 3`, el HUD y la barra de estado muestran pulgadas con tres decimales mientras `board_geometry` sigue publicando milímetros; `get_settings` devuelve el valor escrito y un valor fuera de `mm`/`in` se rechaza con código propio.
  - `G-DOC-13` — Con `language: "es"` los textos del estado vacío, el HUD y la barra de estado salen en español, y un catálogo ausente deja la interfaz en inglés sin error; el test cambia la preferencia y compara el título del estado vacío.
- **Depende de.** O10 entera (`G-DOC-08`, `G-DOC-09` y `G-DOC-13` dependen de `G-DOC-01`).
- **Desbloquea.** Las ocho filas `deseable` de `08` §5.4 y §5.8 que apuntan a `G-DOC-08` (`Toggle Grid
  Snap`, `Toggle Grid Lines`, `Toggle Axis`, `Toggle Workspace`, `Snap to grid`, `Snap to corner`) sin
  crear brecha propia. `G-GEO-13` (O23) completa el ajuste por clases.
- **Coste.** 450–900 líneas; 3 slices.

#### O13 — Trabajo largo con progreso y sin bloquear

**Objetivo.** Que importar un tablero no congele la ventana.

- **Gaps.** `G-DOC-02` (L). Riesgo Task Size: ninguno.
- **Salida.** `G-DOC-02` — Importar `fixtures/corpus/kicad-2l-simple` desde la ventana no bloquea el hilo de UI: durante la importación, `document_status` responde antes de que el comando de importación termine y la barra de estado muestra un progreso que cambia al menos una vez.
- **Depende de.** Nada técnico; conviene después de O3–O6 para que el corpus que se importa en la prueba
  sea el que entra entero.
- **Desbloquea.** O34 por la cadena `G-DOC-02 → G-DOC-11`, que `06` §5.11 llama la más larga del set.
- **Coste.** 350–450 líneas; 2 slices.

#### O14 — Borrar lo que se cargó no es autoría

**Objetivo.** Que borrar una entidad desde la ventana sea un comando del producto y no sólo del motor.

- **Gaps.** `G-UI-03` (S). Riesgo Task Size: ninguno.
- **Salida.** `G-UI-03` — Seleccionar una entidad y borrarla la quita del documento y del lienzo, es un paso de deshacer, y una entidad citada por un toolpath se rechaza nombrándolo.
- **Depende de.** O9 (`G-DOC-05`, para que la selección exista en el lienzo) y O10 (`G-DOC-06`, la tabla
  de comandos de capa). Toca la tabla de comandos y la ribbon, superficies compartidas (§5).
- **Desbloquea.** La fila `Delete` de `08` §5.2, `imprescindible`, que es la única de ese grupo que el
  visor no puede dejar pendiente: borrar algo que se abrió no es autoría.
- **Coste.** 60–120 líneas; 1 slice.

#### O15 — Fallo visible y reportable

**Objetivo.** Que un pánico se pueda ver y que su ruta esté a mano.

- **Gaps.** `G-DOC-12` (S). Riesgo Task Size: ninguno.
- **Salida.** `G-DOC-12` — Un pánico provocado en un comando deja una entrada con el mensaje en el archivo de log bajo el directorio de datos, y la ventana muestra el texto del error con la ruta del log; ambos se comprueban en un test que provoca el pánico y lee el archivo.
- **Depende de.** Nada.
- **Desbloquea.** O33 (`G-UI-17`), cuyo criterio pide la ruta del log, y la fila `Error Log` de `08` §5.4.
- **Coste.** 60–120 líneas; 1 slice.

### 3.4 Tramo 3 — El programa emitido

Todas las olas de este tramo llevan **riesgo Task Size item 3**: cambian la salida que un consumidor
existente usa. Eso obliga a que cada una re-pine su golden con revisión del diff, y a que **no corran dos
a la vez** (§5).

#### O16 — Parametría del programa

**Objetivo.** Que la Z segura, el dwell, el parque final y el sentido del husillo sean parámetros.

- **Gaps.** `G-JOB-04` (S) · `G-JOB-06` (S) · `G-JOB-07` (S) · `G-JOB-19` (S). Riesgo Task Size: item 3.
- **Salida.**
  - `G-JOB-04` — Un `safe_z` de 2 mm en el documento produce `Z2.000` en todos los rápidos y retracts del programa emitido, y el valor por defecto sigue siendo 5,0 mm.
  - `G-JOB-06` — Un `dwell` de 1 s emite una pausa `G4 P1` entre el arranque y el primer movimiento, y el recuento de bloques crece en uno.
  - `G-JOB-07` — Un `end_xy` de (10, 10) y `end_z` de 2 mm producen un último rápido a esa posición antes del `FOOTER`.
  - `G-JOB-19` — Un husillo declarado CCW emite `M4 [S]` en la cabecera y CW emite `M3 [S]`; el resto del programa no cambia.
- **Depende de.** Nada entre sí; las cuatro tocan `cam-model`, `cam-move` y `cam-post`.
- **Desbloquea.** Nada declarado. O20 va después para no re-pinar dos veces los mismos goldens.
- **Coste.** 240–480 líneas; 2 slices.

#### O17 — Plunge, extracut y mouse bites

**Objetivo.** Que el plunge pueda ser rápido, que el contorno pueda solaparse y que los mouse bites
tengan números.

- **Gaps.** `G-JOB-05` (M) · `G-JOB-08` (S) · `G-JOB-09` (S). Riesgo Task Size: item 3.
- **Salida.**
  - `G-JOB-05` — Con plunging en rápido, el bloque del plunge emite `G0` y con avance `G1[F]`; el resto del programa es idéntico.
  - `G-JOB-08` — Un `extracut_length` de 0,1 mm alarga el primer tramo cortante en 0,1 mm, el punto de cierre sigue existiendo y el recuento de moves no baja.
  - `G-JOB-09` — Un tab mouse-bite con ⌀0,4 mm y paso 1,0 mm produce exactamente max(2, round(span/1,0)) taladros en el span y cada plunge lleva el diámetro pedido, no el 0,8 mm de hoy.
- **Depende de.** Nada entre sí.
- **Desbloquea.** Nada declarado; cierra tres parámetros que hoy no tienen campo o llamador.
- **Coste.** 270–540 líneas; 2 slices.

#### O18 — Agrupar por herramienta y ordenar los paths

**Objetivo.** Que un T1–T2–T1 no cambie de herramienta dos veces y que el orden de los paths sea una
decisión.

- **Gaps.** `G-JOB-01` (M) · `G-JOB-03` (M). Riesgo Task Size: item 3.
- **Salida.**
  - `G-JOB-01` — Con dos contornos separados y el optimizador activo, el segundo rápido sale más corto que en orden documental, el recuento de moves no cambia y dos corridas dan el mismo `MoveStream`.
  - `G-JOB-03` — Un documento con toolpaths T1, T2 y T1 emite un solo bloque `TOOLCHANGE` (el del paso de T1 a T2) y los dos toolpaths de T1 caen en un único bloque de herramienta.
- **Depende de.** Nada entre sí.
- **Desbloquea.** Nada declarado. Es la mitad del `MoveStream` que O34 va a publicar, así que O34 va
  después.
- **Coste.** 300–600 líneas; 2 slices.

#### O19 — Pasadas Z, punta en V y los dos parámetros de NCC que nadie lee

**Objetivo.** Que el aislamiento baje en pasadas, que una punta en V derive su profundidad, y que
`connect`, `contour` y `direction` de NCC cambien algo o desaparezcan del modelo y de la UI.

- **Gaps.** `G-JOB-02` (M) · `G-JOB-12` (S) · `G-JOB-20` (S) · `G-JOB-10` (S). Riesgo Task Size: item 3.
- **Salida.**
  - `G-JOB-02` — Aislar con `cut_depth` 0,6 mm y `pass_depth` 0,2 mm produce tres bajadas a -0,2/-0,4/-0,6 por contorno, en ese orden, y el triple de moves cortantes que una pasada.
  - `G-JOB-12` — Con ángulo incluido y punta declarados en la biblioteca, el aislamiento de ancho objetivo 0,3 mm baja a la profundidad que da `vbit_isolation_depth_mm` y no al diámetro nominal.
  - `G-JOB-20` — Con `direction: Conventional` cada contorno del relleno de NCC sale con el sentido inverso al de `Climb` y el resto de moves y de bloques del programa no cambia; hoy los dos valores producen el mismo `MoveStream`.
  - `G-JOB-10` — Con `contour` activo el programa contiene, además del relleno, un contorno del límite despejado; con `connect` el número de retracts entre islas baja y ningún move cortante cambia.
- **Depende de.** Nada entre sí. `G-JOB-10` y `G-JOB-20` cierran dos garantías incumplidas (DIV-JOB-5 y
  DIV-JOB-6, `06` §6): la interfaz ofrece casillas y un selector que hoy no cambian un solo move.
- **Desbloquea.** `G-UI-22` (O31) comparte con `G-JOB-12` la misma ley de punta en V, y por eso la
  calculadora va después del tramo 3 aunque no dependa de él: su criterio compara contra la derivación
  que aquí queda como única.
- **Coste.** 330–660 líneas; 2 slices.

#### O20 — Rest machining, estadísticas y revisión del programa

**Objetivo.** Que un segundo pase de rest no repita trabajo, que el programa se pueda leer antes de
exportarlo y que el trabajo publique su tiempo y su distancia.

- **Gaps.** `G-JOB-11` (L) · `G-JOB-17` (S) · `G-JOB-15` (M). Riesgo Task Size: item 3.
- **Salida.**
  - `G-JOB-11` — Un segundo pase de rest sobre la misma capa no repite ningún move que el primero ya cubrió y su `path_mm` es menor que el del primero.
  - `G-JOB-17` — El texto de `cam_program` se muestra y coincide carácter a carácter con el archivo que escribe `cam_program_write` para el mismo documento.
  - `G-JOB-15` — Un documento con un toolpath publica un tiempo total y una distancia de viaje y de corte; el tiempo coincide con `seconds_for` del mismo `MoveStream` dentro de 1 ms.
- **Depende de.** O16 y O18 para no re-pinar dos veces: `G-JOB-15` mide el tiempo de un `MoveStream` que
  las dos mueven (su `Depende de` declarado es `src-tauri/src/lib.rs:911-912`).
- **Desbloquea.** Nada declarado; O34 va después porque `G-JOB-15` es la cifra que su simulación va a
  mostrar. `G-JOB-17` cierra además la fila `Toggle Code Editor` de `08` §5.4.
- **Coste.** 560–870 líneas; 3 slices.

#### O21 — Slots y panelizado

**Objetivo.** Que un slot del documento se mecanice y que una rejilla de copias sea una operación.

- **Gaps.** `G-JOB-13` (M) · `G-JOB-14` (L). Riesgo Task Size: item 3.
- **Salida.**
  - `G-JOB-13` — Un slot del documento produce o un taladro en su punto medio o una trayectoria de su longitud a la profundidad pedida, según el modo, sin rechazo.
  - `G-JOB-14` — Un `Panelize` de 2x2 con separación 2 mm emite cuatro copias del contorno a las posiciones de la rejilla y el recuento de moves es exactamente el cuádruple.
- **Depende de.** Nada entre sí; el generador rechaza hoy las dos rutas (`crates/cam-app/src/generate.rs`).
- **Desbloquea.** La fila `Panel` de `08` §5.8, que apunta a `G-JOB-14`.
- **Coste.** 500–750 líneas; 2 slices.

### 3.5 Tramo 4 — La ficha de herramienta y el diagnóstico

Es lo que queda vivo de `03` después de S6: la ficha que cualquier toolpath necesita y el diagnóstico
que el visor sigue mostrando. Ninguna ola de este tramo autoriza geometría.

#### O22 — La ficha de herramienta y su huella

**Objetivo.** Que la ficha guarde ventana de diámetro y destino, y que la huella de cada tipo de
herramienta sea la que es.

- **Gaps.** `G-GEO-07` (M) · `G-GEO-08` (S) · `G-GEO-09` (S). Riesgo Task Size: item 3 (`G-GEO-07`
  cambia la forma que el barrido produce).
- **Salida.**
  - `G-GEO-07` — `ToolShape` cubre los siete `ToolKind`, o la generación rechaza nombrándolos los tipos que no puede barrer; simular una `ball-nose` de 6 mm deja una semiesfera de 3 mm de radio de punta y no un cilindro; el rechazo y la huella se verifican en la misma prueba.
  - `G-GEO-08` — La ficha guarda dos longitudes, con `tol_min <= tol_max` y `tol_min >= 0`; una ventana invertida se rechaza con su propia frase; exportar e importar la biblioteca reproduce la ventana.
  - `G-GEO-09` — La ficha guarda un destino de un conjunto cerrado; cambiar de destino no toca geometría ni avances; la biblioteca se agrupa u ordena por destino y una herramienta sin destino se informa como tal en vez de caer en un valor por defecto silencioso.
- **Depende de.** Nada entre sí; las tres viven en `cam-store` (biblioteca) y en `cam-move`.
- **Desbloquea.** O31 (`G-UI-22`) lee el diámetro y el ángulo incluido de esta ficha; cierra tres campos
  de la ficha y la huella de la herramienta en el barrido (C-GEO-35, C-GEO-36, C-GEO-40).
- **Coste.** 270–540 líneas; 2 slices.

#### O23 — Paso de rejilla y diagnóstico de validez

**Objetivo.** Que el paso de la rejilla sea un número por eje y que una shell diga por qué un contorno
está mal.

- **Gaps.** `G-GEO-13` (S) · `G-GEO-15` (S). Riesgo Task Size: ninguno.
- **Salida.**
  - `G-GEO-13` — El paso es un número por eje que el snap respeta; cero desactiva esa clase de snap y el chip lo dice (`Grid —`); con el enlace activo, teclear X copia Y.
  - `G-GEO-15` — La shell muestra por entidad seleccionada: cerrado o hueco de apertura en mm, auto-intersecciones con coordenada y par de segmentos, y segmentos degenerados; los números coinciden con los de `cam-cli check` sobre el mismo documento.
- **Depende de.** O12 (`G-DOC-08` declara `gridX`, `gridY` y `snapMax`, que es donde el paso por eje
  persiste) y O9 (la selección por entidad que `G-GEO-15` necesita).
- **Desbloquea.** La fila `Toggle Corner Snap` de `08` §5.9.
- **Coste.** 120–240 líneas; 1 slice.

### 3.6 Tramo 5 — Exportación y automatización

#### O24 — Exportación de intercambio desde la ventana y guardar la vista

**Objetivo.** Que el diálogo escriba el mismo DXF que la CLI y que la vista se pueda guardar.

- **Gaps.** `G-EXP-02` (M) · `G-EXP-03` (S). Riesgo Task Size: item 5 (las dos añaden una dependencia al
  binario entregado).
- **Salida.**
  - `G-EXP-02` — El diálogo de exportación del documento escribe `out.dxf` y `cam-cli export --format dxf` sobre el mismo `.cmc` produce los mismos bytes; con un documento que el formato no lleva, la ventana no escribe archivo y nombra el motivo.
  - `G-EXP-03` — Guardar la vista produce un archivo que se abre fuera y cuyo encuadre coincide con la pantalla en el momento de guardar.
- **Depende de.** El visor de T1, que ya está en `paridad` (C-DOC-28), y el tramo 1 para que el documento
  que se exporta sea el que entra entero. `06` §5.11 declara `G-EXP-03 ← T1 (visor)` y no nombra una
  ola; la dependencia de O7 es de reproducibilidad, no de corrección.
- **Desbloquea.** Las filas `Export SVG/DXF/Excellon/Gerber` y `Export PNG` de `08` §5.1, que hoy son
  `sustituido` por la CLI o `ausente`.
- **Coste.** 210–420 líneas; 2 slices.

#### O25 — PDF y catálogo de post-procesadores

**Objetivo.** Que se pueda imprimir a PDF y que un `.pp` copiado al directorio de datos aparezca en el
selector.

- **Gaps.** `G-EXP-04` (M) · `G-EXP-05` (M). Riesgo Task Size: item 5 (`G-EXP-04`) y item 2 (`G-EXP-05`,
  superficie de seguridad).
- **Salida.**
  - `G-EXP-04` — Imprimir a PDF un documento con dos objetos produce un PDF de dos páginas cuya geometría coincide con los bounds de cada objeto dentro de 0,1 mm.
  - `G-EXP-05` — Un `.pp` copiado al directorio de datos de la app aparece en el selector sin escribir su ruta, el archivo elegido se valida con `parse_post` antes de usarse y un `.pp` inválido se rechaza nombrando el archivo y sin cambiar el post vigente.
- **Depende de.** Nada entre sí.
- **Desbloquea.** La fila `Print (PDF)` de `08` §5.1 y la capacidad C-EXP-15 (añadir un `.pp` propio sin
  pasar la ruta en cada uso), que hoy no tiene gap y se cierra con `G-EXP-05`.
- **Coste.** 300–600 líneas; 2 slices.

#### O26 — Script desde la ventana y parámetros nombrados

**Objetivo.** Que la ventana ejecute un `.cam` con el mismo reporte que la CLI y que un script reciba
parámetros.

- **Gaps.** `G-EXP-06` (M) · `G-EXP-07` (S). Riesgo Task Size: item 1 (`G-EXP-06` escribe datos del
  usuario).
- **Salida.**
  - `G-EXP-06` — La ventana ejecuta un `.cam` sobre el documento abierto y muestra el mismo reporte y el mismo diagnóstico `line L:C` que `cam-cli script` sobre el mismo archivo y documento.
  - `G-EXP-07` — `cam-cli script` acepta al menos un parámetro nombrado que el script lee, y una referencia a un parámetro no provisto falla con código 2 nombrando el parámetro.
- **Depende de.** Nada entre sí.
- **Desbloquea.** La fila `Run Script` de `08` §5.1.
- **Coste.** 210–420 líneas; 2 slices.

#### O27 — Control de flujo y emisión dentro del script

**Objetivo.** Que un script repita un bloque por fila y que importe y emita en la misma ejecución.

- **Gaps.** `G-EXP-08` (M) · `G-EXP-10` (M). Riesgo Task Size: ninguno.
- **Salida.**
  - `G-EXP-08` — Un script repite un bloque por cada fila de un archivo y el reporte nombra la iteración; el documento resultante es igual al de N invocaciones equivalentes.
  - `G-EXP-10` — Un solo `cam-cli script` ejecuta import, isolate y export sobre el mismo documento y termina con el código del primer subcomando que falla, sin escribir el documento.
- **Depende de.** O3 (`G-EXP-10` necesita `import` en el lenguaje de script, que es la misma entrada
  documental que `G-IMP-02`).
- **Desbloquea.** La fila `New Script`/`Open Example` de `08` §5.1, que hoy se descarta por no tener
  lenguaje.
- **Coste.** 300–600 líneas; 2 slices.

#### O28 — Preferencias de mecanizado, intercambio y directorio de datos

**Objetivo.** Que el diálogo de programa recuerde lo último usado, que las preferencias viajen y que el
directorio de datos sea elegible.

- **Gaps.** `G-EXP-11` (S) · `G-EXP-12` (S) · `G-EXP-13` (S). Riesgo Task Size: item 1 (`G-EXP-11` y
  `G-EXP-12` escriben datos del usuario).
- **Salida.**
  - `G-EXP-11` — Tras reiniciar, el diálogo de programa trae puestos el último diámetro, avance, plunge y husillo usados, y el valor escrito es el que `settings.json` guarda.
  - `G-EXP-12` — Exportar las preferencias a un archivo y reimportarlas en una instalación nueva reproduce los mismos valores sin editar JSON a mano, y un archivo inválido se rechaza sin cambiar los vigentes.
  - `G-EXP-13` — Arrancar el host con un directorio de datos alternativo escribe allí `settings.json`, `recents.json` y `tools.sqlite` y ninguno en el directorio por defecto.
- **Depende de.** O10 (`G-DOC-01`) para que el archivo de preferencias tenga versión antes de exportarlo.
- **Desbloquea.** Las filas `Open Config`, `Import/Export Preferences` y `Backup > Save Preferences` de
  `08` §5.1.
- **Coste.** 180–360 líneas; 1 slice.

#### O29 — Gerber de salida con aperturas y flashes

**Objetivo.** Que el Gerber exportado re-emita la tabla de aperturas y los flashes en vez de sólo
regiones.

- **Gaps.** `G-EXP-14` (L). Riesgo Task Size: ninguno.
- **Salida.** `G-EXP-14` — Exportar al Gerber un documento importado de un archivo con tres aperturas y doce flashes produce un archivo cuyo texto declara tres `%ADD` y doce `D03`, y cuyas regiones, imageadas, coinciden con las del original dentro de 1e-3 mm.
- **Depende de.** O5 (`G-IMP-06`, cadena `G-IMP-06 → G-EXP-14` de `06` §5.11): sin tabla de aperturas en
  el documento no hay nada que re-emitir.
- **Desbloquea.** La fila `Export Gerber` de `08` §5.1, hoy `deseable` y con la nota de que el archivo
  actual no re-emite el original.
- **Coste.** 350–450 líneas; 2 slices.

#### O30 — Abrir un G-code existente

**Objetivo.** Que un programa ya emitido se pueda abrir como job y verse igual que su documento de
origen.

- **Gaps.** `G-UI-01` (L). Riesgo Task Size: ninguno.
- **Salida.** `G-UI-01` — Abrir un `.gcode` de `fixtures/` produce un `MoveStream` del mismo número de movimientos y el mismo tiempo que su documento de origen; un archivo que el lector no entiende se rechaza nombrando la línea.
- **Depende de.** `cam-post` como lector; `08` §7 lo declara tamaño L precisamente por eso. Comparte
  criterio con C-JOB-31, que es su fila de capacidad.
- **Desbloquea.** La fila `Open G-Code` de `08` §5.1 y, aguas arriba, la lectura de G-code que `04`
  difiere (C-JOB-31).
- **Coste.** 350–450 líneas; 2 slices.

### 3.7 Tramo 6 — Distribución: la calculadora y las ventanas

S6 las construye, y cada una tiene su muro: son tres PRs pequeñas, independientes entre sí, y ninguna se
mezcla con el trabajo de superficie. La calculadora va después del tramo 3 y de O22 porque su criterio
compara contra la derivación de la punta en V y lee la ficha; las dos ventanas van después de O15 porque
el informe de un fallo publica la ruta del log.

#### O31 — La calculadora de V-bit y avances

**Objetivo.** Que se pueda saber cuánto baja una punta en V para un ancho de corte, sin salir del banco.

- **Gaps.** `G-UI-22` (S). Riesgo Task Size: ninguno.
- **Salida.** `G-UI-22` — Con diámetro y ángulo incluido, la calculadora da la profundidad para un ancho de corte pedido, y el número coincide con el que `cam-cli isolate` deriva de los mismos datos.
- **Depende de.** O22 (la ficha guarda el diámetro y el ángulo incluido con su validación) y, para el
  criterio, de la derivación de `G-JOB-12` (O19): las dos tienen que ser la misma ley, no dos fórmulas
  que coinciden hoy.
- **Desbloquea.** La fila `Calculators` de `08` §5.8, que era `imprescindible` y no tenía comando.
- **Coste.** 60–120 líneas; 1 slice.

#### O32 — Acerca de

**Objetivo.** Que la ventana diga qué versión es, sin que nadie la teclee.

- **Gaps.** `G-UI-18` (S). Riesgo Task Size: ninguno.
- **Salida.** `G-UI-18` — El diálogo muestra la versión del manifiesto de Tauri y la del esquema del documento, y ninguna de las dos se teclea a mano.
- **Depende de.** Nada.
- **Desbloquea.** La fila `About` de `08` §5.7, y el dato de versión que `G-UI-17` (O33) publica en el
  informe de un fallo.
- **Coste.** 60–120 líneas; 1 slice.

#### O33 — Informar de un fallo

**Objetivo.** Que quien reporta un fallo tenga la versión, el sistema y la ruta del log en un solo sitio.

- **Gaps.** `G-UI-17` (S). Riesgo Task Size: ninguno.
- **Salida.** `G-UI-17` — El comando abre un destino con la versión, el sistema y la ruta del log; sin log escrito el texto lo dice en vez de inventar una ruta.
- **Depende de.** O15 (`G-DOC-12`, la ruta del log que este comando publica) y O32 (`G-UI-18`, la
  versión).
- **Desbloquea.** La fila `Report a bug` de `08` §5.7, `imprescindible`: el producto se distribuye fuera
  de este repositorio y hoy no hay camino desde un fallo hasta quien lo puede arreglar.
- **Coste.** 60–120 líneas; 1 slice.

### 3.8 Tramo 7 — Cierre: la ventana ve lo que el motor sabe

#### O34 — Simulación y vista 3D en el host del producto

**Objetivo.** Que la ventana del producto simule el mismo `MoveStream` que emite y publique la malla de
la superficie mecanizada.

- **Gaps.** `G-JOB-16` (M) · `G-DOC-11` (L). Riesgo Task Size: item 5 (`G-JOB-16`).
- **Salida.**
  - `G-JOB-16` — La simulación y `cam_program` parten del mismo `MoveStream`: cambiar un avance en el documento cambia el tiempo simulado y el texto emitido en la misma proporción.
  - `G-DOC-11` — La ventana Tauri enlaza `cam-view` y `cam-sim` y publica un comando que devuelve la malla de la superficie simulada del documento abierto; con un documento de `fixtures/` la malla tiene más de cero triángulos y `cam_output` deja de responder `NotAvailableInBuild` para simulación.
- **Depende de.** O13 (`G-DOC-02`), O18 (`G-JOB-01`/`G-JOB-03` para el `MoveStream`) y O20
  (`G-JOB-15`). Es el final de la cadena que `06` §5.11 llama la más larga del set
  (`G-DOC-11 ← dominio 04 y G-DOC-02`), y `G-JOB-16` ↔ `G-DOC-11` son las dos mitades del mismo cable.
- **Desbloquea.** El cierre de C-DOC-29, C-DOC-34 y C-JOB-26, y la fila `Experimental > 3D Area` de
  `08` §5.3. La puerta A de §6 ya está resuelta (143): la ventana del producto es el host Tauri.
- **Coste.** 500–750 líneas; 2 slices.

### 3.9 El total, dicho sin adornos

| Tramo | Olas | Gaps | Líneas autoradas | Slices |
|---|---:|---:|---:|---:|
| 0 — El instrumento y lo que se pierde | O1–O2 | 2 | 210–420 | 2 |
| 1 — La puerta: importación | O3–O6 | 10 | 1.340–2.430 | 8 |
| 2 — La superficie del visor | O7–O15 | 21 | 2.270–4.290 | 15 |
| 3 — El programa emitido | O16–O21 | 18 | 2.200–3.900 | 13 |
| 4 — La ficha de herramienta y el diagnóstico | O22–O23 | 5 | 390–780 | 3 |
| 5 — Exportación y automatización | O24–O30 | 13 | 1.900–3.300 | 13 |
| 6 — Distribución: calculadora y ventanas | O31–O33 | 3 | 180–360 | 3 |
| 7 — Cierre: la ventana ve lo que el motor sabe | O34 | 2 | 500–750 | 2 |
| **Total** | **34 olas** | **74** | **8.990–16.230** | **59** |

- **74 gaps** programados: los 53 vivos de capacidad, los 7 que el Tramo 1 cumplió —siguen en su ola
  como la medición que los cerró— y los 14 `G-UI-*` vivos. Ni uno `retirado (S6)`.
- **59 slices** de ≤400 líneas autoradas: es el número de PRs que alguien tendrá que revisar.
- La diferencia entre el extremo bajo y el alto no es una horquilla de calendario: es la escala S/M/L que
  declararon los documentos de origen, no una medición, y un L puede ser 350 o 450 líneas según cuánta
  superficie arrastre. Lo que **no** es un rango es el número de slices: sale de dividir por el techo de
  400.

---

## 4. Cadenas críticas

Las cadenas que deciden la longitud total, copiadas de `06` §5.11 y anotadas con la ola que las cierra.

| Cadena (declarada en `06` §5.11) | Olas que la recorren | Longitud |
|---|---|---|
| `G-DOC-11` ← dominio `04` y `G-DOC-02` | O13 → O18 → O20 → O34 | **La más larga del set** |
| `G-DOC-01` → `G-DOC-08`, `G-DOC-09`, `G-DOC-13` | O10 → O12 | 2 eslabones |
| `G-IMP-02` → `G-IMP-07` | O3 → O6 | 2 eslabones |
| `G-IMP-06` → `G-EXP-14` | O5 → O29 | 2 eslabones, cruza de `02` a `05` |
| `G-EXP-03` ← visor de T1 | O24 (el visor ya existe en `paridad`; O7 lo hace reproducible) | 1 eslabón |
| `G-JOB-16` ↔ `G-DOC-11` | O34 (una sola ola, dos mitades) | acoplada |
| `G-DOC-04`, único gap del autoguardado | O11 | aislada |

La cadena de la geometría de autoría —`G-GEO-01` → `G-GEO-02` → `G-GEO-04`, `G-GEO-12`, y su rama a
`G-EXP-09`— **ya no está en esta tabla**: sus cinco gaps y su rama se retiraron con S6 y §8.1 las nombra
una vez. Si S6 se revierte, esa cadena vuelve a ser la más larga del set después de `G-DOC-11`, y su
orden es el que tenía la versión anterior de esta página.

**El camino crítico es `G-DOC-02 → G-JOB-16 → G-DOC-11`, es decir O13 → O18 → O20 → O34.** Lo es por
tres razones acumuladas y no por una: la cadena es la más larga que declaró la matriz; las cuatro olas
del camino suman 1.710–2.670 líneas y llevan tres de los siete gaps de tamaño L del set (`G-DOC-02`,
`G-JOB-11`, `G-DOC-11`, con `G-IMP-04`, `G-JOB-14`, `G-EXP-14` y `G-UI-01` fuera del camino); y la
última ola depende de que el `MoveStream` del tramo 3 ya sea el definitivo, así que **cualquier re-pin de
los goldens del tramo 3 después de O34 vuelve a abrir O34**. Consecuencia de planificación: el tramo 3 no
se puede dar por cerrado mientras O34 esté pendiente, y a la inversa, empezar O34 antes de O18/O20 es
trabajo que se tira.

Ninguna otra cadena compite en longitud, pero una es **cuello de botella de revisión**: `G-IMP-02 →
G-IMP-07` (O3 → O6), porque cada eslabón es la única ola que puede tocar el lector (§5).

---

## 5. Carriles paralelos

### 5.1 Lo que puede correr a la vez

Cuatro carriles, y sólo dos corren a la vez (§5.3). El quinto de la versión anterior —la autoría en la
ventana— ya no existe: son 56 filas renunciadas y 8 gaps retirados.

| Carril | Olas | Superficie principal |
|---|---|---|
| Lector | O3, O4, O5, O6 | `cam-gerber/`, `cam-excellon/`, `cam-import/` |
| Emisor | O16, O17, O18, O19, O20, O21 | `cam-ops/`, `cam-move/`, `cam-post/`, `src-tauri/src/program.rs` |
| Ventana, preferencias y superficie | O7, O8, O9, O10, O11, O12, O13, O14, O15, O23, O24, O26, O28, O31, O32, O33 | `src-tauri/src/lib.rs` (ajustes y comandos), `src/`, la ribbon |
| Ficha y motor geométrico | O22 | `cam-store/src/tools.rs`, `cam-move/` |

Los tramos 5 y 7 no forman carril propio: O24, O26 y O28 son ventana; O25, O27, O29 y O30 son
herramienta y lector; O34 enlaza crates en el host y se serializa con el emisor por el `MoveStream`.

### 5.2 Lo que no puede correr junto, y por qué

- **Dos olas del emisor.** Todas llevan riesgo item 3 y mueven los mismos goldens
  (`fixtures/baseline/*.json`) y los mismos tests de emisión: dos re-pins a la vez hacen que la
  divergencia no tenga dueño.
- **Cualquier ola de UI con otra ola de UI.** La ribbon de una sola pestaña
  (`src/lib/components/organisms/RibbonToolbar.svelte:56`) y la página del banco de trabajo son la misma
  superficie: se serializan O7…O15 y O23, O24, O26, O28, O31, O32, O33.
- **O10, O12 y O28 entre sí.** Comparten el archivo de preferencias y su escritor; `G-DOC-01` cambia su
  forma (etiqueta de versión) y `G-EXP-11`/`G-EXP-12` la consumen.
- **O5 con O29.** `G-EXP-14` necesita la tabla de aperturas que `G-IMP-06` mete en el documento.
- **O6 con O19.** `G-IMP-04` toca el núcleo booleano, que `G-JOB-02` y `G-JOB-10` usan para el relleno.
- **O9 y O14 con O8.** Las tres añaden comandos al mismo registro del IPC
  (`src-tauri/src/lib.rs:2311`) y a la misma ribbon: es el par de archivos con más conflictos del plan.
- **Dos olas que cambien estados de `06`.** El recuento de §3 de la matriz se recalcula entero; dos olas
  que lo muevan a la vez producen un número que nadie puede atribuir.
- **Cualquier ola con un cambio de esquema del documento** (`cam-model`): O5 (aperturas), O16/O17/O19
  (parámetros), O22 (ficha). El esquema se toca de a uno.

### 5.3 El límite práctico

Con dos carriles activos el plan sigue siendo revisable; con cuatro, no: cada ola de UI y cada ola del
emisor pide la misma persona. El plan está dimensionado para **dos carriles simultáneos** y el orden de
§3 es el orden en que se cierran las dependencias, no una propuesta de cuatro equipos.

---

## 6. Puertas de decisión humana

### 6.1 Las seis preguntas de producto ya están respondidas

S6 (L4 de `odd/tasks/138-flatcam-parity.md`) cerró las seis preguntas que `08` §8 dejó planteadas. Se
registran aquí como **respondidas**, con su efecto en este plan, porque una puerta abierta que ya tiene
respuesta es una invitación a re-litigarla:

| Pregunta | Respuesta | Efecto en este roadmap |
|---|---|---|
| ¿Autoría en la ribbon o visor? | **Visor** | Sin tramo de autoría: 19 gaps retirados, 56 filas de comando renunciadas; el tramo 2 es superficie de visor |
| ¿El origen de trabajo se fija en la app? | **No: sale del tablero** | No hay ola de origen; `G-UI-05` y `G-UI-06` retirados y la fila `Set Origin` descartada |
| ¿Los comandos de viso-confort entran en la misma ola? | **Sí, y son los primeros** | O7 y O8 abren el tramo 2, antes que el ciclo del documento |
| ¿La doble cara se alinea en la app? | **No: es procedimiento de taller** | No hay ola de doble cara; `G-UI-21` retirado |
| ¿Entra la calculadora de V-bit y avances? | **Sí** | O31, con muro propio |
| ¿Se construyen «Informar de un fallo» y «Acerca de»? | **Sí: el producto se distribuye fuera** | O32 y O33, una PR cada una |

Lo que sigue siendo propuesta del redactor —`View source`, `Enable/Disable non-selected`, `Shortcuts
List`, `Film`, `Thieving`, `Markers`, `Punch`, `Levelling`, `Distance`, `Jump to Location`— no es una
puerta: es la lista de §8.5 y el humano puede revertirla fila a fila sin tocar ninguna decisión de
producto.

### 6.2 Las puertas abiertas, y su cierre

**Puerta A — ¿Cuál es la shell? Resuelta (143): es el host Tauri.** `01` y `06` §6 (DIV-DOC-2) dejaron
esta pregunta abierta: la página de contenedores declaraba el shell egui «heredado, deprecated, no recibe
trabajo nuevo», mientras las páginas de simulación y de autoría lo trataban como la interfaz que tiene el
preview 3D y la edición de geometría. El humano la cerró al retirar `cam-ui` y su binario `cam-desktop`
(`odd/tasks/143-retire-egui-shell.md`, S1): **la ventana del producto es el host Tauri y no hay otra
superficie**, así que la pregunta tiene una sola respuesta, y `docs/architecture/c4-containers.md` ya no
describe un segundo shell.
*Consecuencia sobre lo que condicionaba.* O34 se programa sin condición: `G-DOC-11` se cierra enlazando
`cam-view` y `cam-sim` en el host. Los criterios que preguntaban qué superficie cuenta como «la ventana
del producto» —O7, O8, O9, O14, O23, O24 y O31–O33— tienen desde ahora un solo referente, el host Tauri;
ninguno de ellos nombra la otra opción en §3, así que se leen como están y no hay que reescribir ninguno.
Lo que sí se reasienta son las filas: las capacidades que sólo tenían implementación en `cam-ui` pasan a
`ausente` y no a `parcial` (C-DOC-29, C-DOC-34, C-GEO-31, C-GEO-32, C-GEO-41, C-EXP-22, C-EXP-33,
C-JOB-24 y C-JOB-26), porque un shell retirado no es una implementación; `DIV-DOC-2` queda resuelta en
`06` §6 y `06` §3 recontó los estados.

**Puerta B — ¿Se mete la medición del corpus en el gate? Resuelta: sí, con el baseline opt-in.** El
humano decidió que `scripts/parity/run.sh` corra siempre en `scripts/check.sh` y que
`scripts/baseline/run.sh` corra sólo cuando `FLATCAM_PYTHON` apunte a un intérprete ejecutable con
FlatCAM; sin la variable el gate imprime un `skip` que la nombra. La razón es que no hay checkout de
FlatCAM garantizado en ninguna máquina —ni en CI, y menos en Windows, donde el instrumento es
Python/Linux—, así que exigirlo haría rojo a quien no lo tiene, mientras que la medición del corpus no
necesita nada externo y es la que detecta una regresión de paridad. O1 cierra la mitad barata:
comparar los conteos de operación contra los goldens dentro de la suite.
*Consecuencia:* el alcance de O1 no cambia, pero las olas cuyo criterio diga «cae dentro de 1e-3
relativo del de FlatCAM» (O3, O4, O6) ya no se cierran con una medición que no se repite sola: la
paridad se repite en cada gate y el baseline se repite cuando alguien define `FLATCAM_PYTHON`.

---

## 7. Instrumentos que ya existen

El roadmap **no inventa instrumentos**: reutiliza los que el árbol ya tiene y sólo añade el que falta
(O1). Cada uno con su cita.

| Instrumento | Qué mide | Cómo se invoca | Dónde está |
|---|---|---|---|
| Corpus de fabricación | Seis tableros reales con sus roles; lo que el árbol hace de ellos | `scripts/parity/run.sh` | `fixtures/corpus/kicad-2l-simple/parity.json:1` y los otros cinco boards, `scripts/parity/README.md:9` |
| Goldens de paridad | `status`, `polygons`, `contour_area_mm2`, `points`, `tools`, `features` por artefacto, comparados con épsilon relativo 1e-9 | `scripts/parity/run.sh` (falla con divergencia); `--update` re-pina | `scripts/parity/README.md:10` |
| Baseline de FlatCAM | Los mismos conteos medidos con FlatCAM-Plus 1.3.6 sobre el mismo corpus: 66 procesos, ~10 min | `FLATCAM_PYTHON=… scripts/baseline/run.sh` | `fixtures/baseline/kicad-2l-simple.json:1` y los otros cinco, `scripts/baseline/README.md:17`, `:26` |
| Medidor de FlatCAM | La operación concreta (`open_gerber`, `isolate`, `cncjob`, `drillcncjob`) sobre el corpus | lo llama `scripts/baseline/run.sh` | `scripts/baseline/flatcam_measure.py` |
| Tests de integridad del corpus | Que el corpus es el que dice ser: seis roles, procedencia, golden completo, negativas pinadas | `cargo test -p cam-geom --test parity` | `src-tauri/crates/cam-geom/tests/parity.rs:1` |
| Tests de propiedad | Que el álgebra de conjuntos y el offset se sostienen en formas que nadie escribió | `cargo test -p cam-geom` (con sus semillas en `.proptest-regressions`) | `src-tauri/crates/cam-geom/tests/boolean_properties.rs:1` |
| Gate de enlaces | Que ningún `path` relativo de la documentación apunte a algo que no existe | `bash scripts/check-docs.sh` | `scripts/check-docs.sh:1` |
| Gate de citas | Que cada `path:line` resuelva a un archivo y a una línea que existen; `--symbols-strict` además comprueba el identificador que la página nombra al lado | `bash scripts/check-citations.sh`, `bash scripts/check-citations.sh --symbols-strict` | `scripts/check-citations.sh:1`, `scripts/check.sh:14` |
| Gate de estados de gaps | Que ningún hallazgo de `GAPS_CAMCRAFT.md` §3 pierda su id, su estado o su cita | `bash scripts/check-gaps-states.sh` | `scripts/check-gaps-states.sh:1` |
| Gate de registros | Que las fichas de `odd/` conserven su forma | `bash scripts/check-records.sh` | `scripts/check-records.sh:1` |
| Gate principal | Todo lo anterior más biome, svelte-check, `cargo check`, la suite de Rust, vitest y la medición del corpus; el baseline de FlatCAM sólo si `FLATCAM_PYTHON` está definido | `just check` | la receta `check` del `justfile` (el gate no la atribuye: hay dos `justfile` en el árbol), `scripts/check.sh:57` |

### 7.1 La debilidad que quedó

**El baseline de FlatCAM no corre solo.** Desde la Puerta B, `scripts/check.sh` corre la medición del
corpus (`scripts/parity/run.sh`) en cada gate, además de `cargo test --workspace`
(`scripts/check.sh:57`); el baseline (`scripts/baseline/run.sh`) corre sólo cuando `FLATCAM_PYTHON`
apunta a un intérprete con FlatCAM. Los cuatro tests de integridad del corpus siguen `#[ignore]`d en esa
suite desde la tarea 126 porque medían 696 s de los 945 s de un shard
(`.github/workflows/ci.yml:378`): corren sólo en el job `parity`, que es `workflow_dispatch` —un humano lo
despacha— y no en cada push (`.github/workflows/ci.yml:382`, `:396`).

Consecuencia para este roadmap, dicha sin adorno: **una regresión de paridad ya se ve sola en cada gate,
pero una del baseline sólo se ve cuando alguien lo mide con `FLATCAM_PYTHON`.** Toda ola de §3 cuyo
criterio diga «cae dentro de 1e-3 relativo del de FlatCAM» tiene que decir en la PR con qué medición se
cerró, porque el gate no la repite por ella.

---

## 8. Lo que este roadmap no hace

Cada exclusión con su razón verificable. Nada se cae en silencio.

### 8.1 Lo que S6 renunció

**Capacidades: 20 filas y 11 gaps.** Las 19 filas de `03` que S6 sacó de `paridad`, `parcial` y `ausente`
—dibujar una línea, un rectángulo, un círculo, un arco, un polígono y un texto; mover, rotar, escalar,
espejar, inclinar y copiar la selección; el buffer, el eraser, el explode y la simplificación; la unión,
la intersección y la resta; crear un objeto de geometría vacío y fusionar dos objetos— más C-EXP-25
(editar geometría desde un guion). Sus gaps `G-GEO-01`…`G-GEO-06`, `G-GEO-10`…`G-GEO-12`, `G-GEO-14` y
`G-EXP-09` conservan id, sitio y criterio con `Tamaño: retirado (S6)`, y **ninguno se programa aquí**.
`06` §2 lo dice mejor que esta página: no es un hallazgo, es un objetivo acotado, y el código no se movió.

**Comandos: 56 filas y 8 gaps.** Las filas `fuera-de-alcance` de `08` §5 cuya nota cita S6: toda la
autoría geométrica de los tres menús de editor, la creación de geometría (`New > Geometry`, `New >
Gerber`, `New > Excellon`, `Copy`), el tecleo de taladros y ranuras, los editores modales de Gerber y
Excellon, el origen de trabajo (`Set Origin`, `Move to Origin`, `Custom Origin`), la doble cara
(`2-Sided`), el alineado (`Align`) y las transformaciones del menú `Options`. Sus gaps `G-UI-02`,
`G-UI-04`, `G-UI-05`, `G-UI-06`, `G-UI-09`, `G-UI-10`, `G-UI-20` y `G-UI-21` están `retirado (S6)`.
Borrar algo que se abrió sigue en pie y es O14: no es autoría.

### 8.2 Filas sin gap que una decisión escrita renuncia

Seis filas de trabajo que no son el sujeto de ningún gap y que no piden uno, porque una decisión
registrada las saca del objetivo. Se nombran para que no se lean como olvido:

| Fila | Qué es | Decisión que la renuncia |
|---|---|---|
| C-DOC-04 | Elegir la apariencia del **lienzo** (el tema sí entra en `G-DOC-01`) | D1: la apariencia del lienzo es presentación del shell. `G-DOC-01` cierra la mitad del tema; el lienzo oscuro fijo se queda |
| C-DOC-08 | Docks, pestañas y cambio de layout del árbol | D1: es la disposición de widgets de la shell Qt, explícitamente fuera de S5 |
| C-DOC-16 | Llevar el diccionario de opciones de la aplicación dentro del proyecto | `01` §5 y `05` §5 D5: preferencias de app y documento son dos cosas; no hay opciones de mecanizado globales que transportar |
| C-GEO-41 | Editar la geometría del documento desde la interfaz | S6: editar geometría es autoría; el shell que la editaba se retiró con la ficha 143 y ninguna otra superficie la ofrece. Su fila quedó `ausente` en `03`, y el aviso de §8.3 explica por qué |
| C-IMP-27 | Editor de aperturas, trazos, pads y regiones del objeto Gerber | S6: es el editor modal de FlatCAM y editar geometría importada es autoría |
| C-IMP-44 | Editor Excellon: diámetros, arrays, copias, resize | S6: teclear o redimensionar agujeros edita el dato de origen, que viene del CAD |

### 8.3 Filas sin gap que siguen siendo límite conocido

Ocho filas sin gap y sin renuncia. **Este roadmap no les inventa un gap** —no hay criterio que copiar de
su documento— y por eso están en el inciso (b) de §1.5: mientras sigan así, la línea de llegada no se
alcanza. Cada una con su razón:

| Fila | Qué es | Por qué no hay hoy criterio que la cierre |
|---|---|---|
| C-IMP-11 | Primitivas de macro 2, 5, 6 y 7 del Gerber | La documentación de FlatCAM no enumera el conjunto que soporta, así que no hay contra qué comparar; `02` §4 lo dice en su nota |
| C-IMP-19 | Geometría `solid`/`clear`/`follow` por apertura y línea central de cada camino | Su consumidor es la operación Follow de `04`, que hoy se genera desde el contorno; ningún documento del set declaró el criterio, y el roadmap no lo inventa |
| C-IMP-43 | Cargar la biblioteca de herramientas por diámetro al importar (`autoload_db`) | El import no consulta `tools.sqlite`; atarlo por diámetro toca la biblioteca de `03` y no hay criterio declarado en ninguno de los dos documentos |
| C-GEO-31 | Borrar una herramienta de la biblioteca | `03` no tiene gap para ello: `remove_tool` existe en el store y ningún comando IPC la expone. La corrección D5 quedó resuelta con el retiro y la página de la biblioteca documenta la ausencia, pero no hay criterio de cierre |
| C-GEO-32 | Editar avances, pasadas y paso lateral de una herramienta | `03` no tiene gap para ello: el formulario que las editaba se retiró con el shell (143) y el IPC no acepta esas claves. La página de la biblioteca lo dice, y no hay criterio de cierre |
| C-JOB-18 | Cambio de herramienta con aproximación en Z/XY | `04` no tiene gap para él: la fila está `parcial` por tres estilos de toolchange sin aproximación, y la capacidad que falta no tiene criterio escrito |
| C-JOB-30 | Sellar pasta de soldar | El modelo no tiene rol de pasta; `Paint` es de máscara. Es una operación de fabricación y no una autoría, pero no tiene gap ni criterio |
| C-JOB-32 | Rellenar la región de una capa con la herramienta (`paint`) | `PaintParams` está completo y el generador lo rechaza porque `cam-ops` no tiene estrategia; la fila no tiene gap propio |

**Un aviso de clasificación, no una corrección.** C-IMP-27, C-IMP-44 y C-GEO-41 siguen diciendo
`ausente` en su documento —`02` en los dos primeros, `03` en el tercero— aunque una decisión de producto
las renuncie; por el criterio de `03` deberían decir `fuera-de-alcance`.
No se tocan —este roadmap no reclasifica (principio 7)— y se reporta: si el set se reconcilia alguna
vez, esas tres filas son las primeras que hay que mover, y con ellas el contador de `ausente` baja en
tres —de 5 a 3 en `02` y de 4 a 3 en `03`—.

### 8.4 Filas cubiertas sólo en parte por un gap existente

Tres filas que están en el sujeto de un gap, pero no entero. Cambiaron de token con el retiro del shell
(143) —de `parcial` a `ausente`— y su parte sin criterio sigue fuera:

| Fila | Gap que la toca | Qué parte queda fuera |
|---|---|---|
| C-DOC-29 | `G-DOC-11` (O34) | El host enlaza `cam-view`/`cam-sim` y publica la malla, pero **elegir motor por preferencia con repliegue al 2D** no se programa: es presentación de la shell (D1), y hoy el host no enlaza ningún motor de 3D, así que no hay nada que elegir |
| C-DOC-34 | `G-DOC-11` (O34) | El comando devuelve la malla de la superficie simulada; el **campo de alturas y la reproducción** con velocidad, que sólo tenía el shell retirado (143), no tienen criterio propio en el gap |
| C-JOB-26 | `G-DOC-11` (O34) | El gap publica la superficie simulada, no el **recorrido del job con viaje y corte distinguidos**, que el shell retirado sí dibujaba en 3D (143) |

### 8.5 Los comandos que no programa y por qué

**`descartar` que no es decisión de producto (16 filas `ausente`).** `New > Document`, `Import > SVG as
Gerber`, `Import > DXF as Gerber`, `Import > HPGL2 as Geometry`, `Convert Any to Gerber`, `Convert Any to
Excellon`, `View source`, `Enable non-selected`, `Disable non-selected`, `Locate in Object`, `Select
(Gerber)`, `Shortcuts List`, `Levelling`, `Thieving`, `Markers` y `Punch`. Ninguna es autoría ni decisión
de S6: son el modelo de objeto Gerber de FlatCAM, un formato de plotter de pluma, artefactos de
insoladora y comandos que en nuestra superficie saldrían vacíos. La razón por grupos está escrita en
`08` §6 y el humano puede revertirla fila a fila. Mientras no la revierta, no se programan, y una fila
revertida a `imprescindible` pide su gap antes de ser una ola.

**`descartar` que ya está cubierto por otro mecanismo (13 filas `sustituido`).** La consola Tcl, el
guardado de preferencias sin diálogo, el redibujado manual, las conversiones entre tipos de objeto y los
editores modales: `08` §5 dice cuál es el mecanismo en cada fila.

**Capacidades `sustituido` (23 filas).** Ejecutar sin ventana (`cam-cli`), la consola embebida, el
guardado comprimido con nivel, el migrador de proyectos de otra versión, el relleno por unión con buffer
y simplificación configurables, la importación de SVG/DXF sin pasar por el lector Gerber, la
decodificación tolerante con pérdida, los agujeros y ranuras como entidad nativa, la geometría por
herramienta (`multigeo`), las unidades por objeto, la edición de geometría devuelta al proyecto, el
sentido de fresado fijado en el toolpath, la referencia de herramienta por `tool_id`, la tabla de
herramientas por objeto, los parámetros de mecanizado en la operación, la persistencia del job, las
zonas de exclusión respetadas en el travel, el preámbulo y postámbulo en el dialecto, la unión de dos
programas como concatenación, el script desde la `cam-cli`, la operación sin GUI, las preferencias dentro
del proyecto y el script fuera del proyecto. Cada una tiene su mecanismo nombrado en `06` §4; no son
trabajo.

**Divergencias deliberadas (3 filas).** C-IMP-20 (apertura indefinida), C-IMP-35 (supresión de ceros por
preferencia) y C-IMP-37 (diámetros sintéticos). Camcraft eligió otra cosa y lo razonó en `02` §5.2 y
§5.3; se quedan `divergente` a propósito.

### 8.6 Lo que no se puede estimar honestamente todavía

- **`G-IMP-04`** (16 artefactos contra el núcleo booleano): su `Depende de` es el núcleo de
  `cam-geom/src/boolean.rs`, y el número de aristas que hay que arreglar no se sabe hasta que se abre. La
  cifra de 350–450 líneas es la de su tamaño declarado, no una medición.
- **`G-UI-01`** (leer G-code): el único parser del árbol lee el dialecto del post-procesador; el tamaño L
  es una conjetura sobre un lector que no existe.
- **La revalidación de las citas a FlatCAM.** `06` §8 lo advierte: las citas a FlatCAM no están pinadas a
  un commit suyo, así que ningún criterio que se apoye en «lo que FlatCAM mide» se puede revalidar si ese
  árbol cambia. Ese coste no está en ninguna cifra de esta página y no se puede estimar sin fijar la
  revisión.

### 8.7 Lo que este roadmap tampoco hace

No reclasifica ninguna fila de `06` ni de `08`; no promete que cerrar los 67 gaps cierre las 73 filas de
trabajo de capacidad (§1.6); no convierte `06` en una página viva —su recuento se hace al cerrar cada ola, no se
actualiza solo—; y no sustituye la ficha propia del defecto del `.cmc`: `G-DOC-10` guarda el criterio, y
la ficha que arregla la pérdida de datos es otra cosa (L3 de la ficha de la tarea).

---

## 9. Primer paso

**Una acción, hoy: cerrar `G-DOC-10` (O2).** Es la ola más pequeña del plan (S, 60–120 líneas), no
depende de nada, y es la única del set que arregla pérdida de datos del usuario en vez de deuda de
paridad. S6 no la toca: se paga igual con visor que con autoría.

- **Superficies.** `src-tauri/crates/cam-store/src/document.rs:156` (el `extras: BTreeMap::new()` de
  `save_document`) y `src-tauri/crates/cam-store/src/document.rs:171` (`load_document`, que descarta) para el arreglo;
  `src-tauri/crates/cam-store/tests/document.rs` para el test; y
  `docs/features/document-workspace/data.md:43`, cuya fila promete hoy una conservación que el camino de
  producción no cumple y que se corrige en el mismo cambio.
- **Lo que hay que construir.** Que `load_document` devuelva también las entradas que no interpreta y que
  `save_document` las vuelva a escribir sin tocarlas; y el test que arranca de un `.cmc` con
  `assets/logo.png` dentro.
- **Criterio de salida**, copiado de su gap: *Abrir un `.cmc`, añadirle una entrada extra al ZIP, abrirlo
  y guardarlo desde la ventana conserva esa entrada byte a byte; el test parte de un archivo con
  `assets/logo.png` y compara los bytes después del ciclo completo por los comandos IPC.*
- **Por qué no se empieza por O7**, que es la primera ola de superficie y también está desbloqueada: O7
  añade comando donde hoy hay gesto, y O2 arregla un archivo que se pierde. Las dos pueden empezar el
  mismo día en dos carriles distintos; si sólo hay una persona, O2 primero y O7 en cuanto haya un
  carril libre, porque el confort del visor es lo que se usa a diario.
