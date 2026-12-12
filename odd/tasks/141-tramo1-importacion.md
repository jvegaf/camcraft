# 141 — Tramo 1: la puerta de importación (O3–O6)

Cuatro olas del roadmap de paridad (`docs/planning/flatcam-parity/07-roadmap-paridad.md` §3.2), 10 gaps
`G-IMP-*`, declaradas 1.340–2.430 líneas en 8 slices. El oráculo de la ficha 140 probó que esta puerta
no es una ola más: **el aislamiento no mide en ninguno de los seis boards del corpus**, y sin lector
arreglado el oráculo compara negativas en vez de operaciones. Antes de escribirla, la exploración
encontró que el roadmap **atribuye mal** tres de esos rechazos (L3), así que los criterios de abajo
llevan el dueño real al lado.

## Surfaces

- `src-tauri/crates/cam-import/src/`, `src-tauri/crates/cam-gerber/src/`, `src-tauri/crates/cam-excellon/src/`
- `src-tauri/crates/cam-geom/src/boolean.rs` (sólo T4), `src-tauri/crates/cam-model/src/lib.rs` (sólo T3)
- `src-tauri/crates/cam-app/tests/parity_operations.rs` (sólo T0)
- `fixtures/corpus/`, `docs/features/`, `docs/planning/flatcam-parity/`, `odd/tasks/141-*.md`, `odd/tasks/INDEX.md`

## Specs

Cada criterio es **verbatim** del roadmap; el origen es la línea citada.

- **S1 · `G-IMP-02`** — «Un comando acepta `fixtures/corpus/kicad-2l-simple/drill.drl` suelto y produce
  una capa `drill` con 3 herramientas y 88 agujeros, y `mask-top.gbr` suelto produce 126 contornos con
  rol `mask`/`top`.» (`07:213-215`)
- **S2 · `G-IMP-08`** — «Los cinco dialectos importan sin error de línea y sin `Skipped`; uno de ellos
  con geometría idéntica a la de FlatCAM (ε 1e-3).» (`07:213-215`)
- **S3 · `G-IMP-01`** — «Un archivo que declara `%ADD10P,…*%` y sólo hace flashes con `D10` importa
  (`parsed`), no aparece en `warnings`, y su `contour_area_mm2` cae dentro de 1e-3 relativo del de
  FlatCAM para el mismo archivo.» (`07:213-215`)
- **S4 · `G-IMP-09`** — «Un archivo sin cabecera con `T01C0.8` en el cuerpo importa 1 herramienta y sus
  agujeros, y un `R3` produce los 3 agujeros declarados, en las posiciones del archivo.» (`07:229-231`)
- **S5 · `G-IMP-10`** — «Un archivo `INCH,LZ` con coordenadas enteras importa con la misma caja de
  taladro (mm, 4 decimales) que FlatCAM para ese archivo, sin mover ningún agujero.» (`07:229-231`)
- **S6 · `G-IMP-03`** — «`kicad-4l-pours/top` y `kicad-large-pours/bottom` dejan de estar `refused` y su
  área queda dentro de 1e-3 relativo de la que FlatCAM mide para cada una (533 y 266 anillos de su
  lado).» (`07:229-231`)
- **S7 · `G-IMP-05`** — «`import_folder` sobre `fixtures/corpus/kicad-4l-pours` produce una capa por
  artefacto con rol propio para `inner1` e `inner2`, y `unrecognized` queda vacío.» (`07:244-245`)
- **S8 · `G-IMP-06`** — «El documento importado de `kicad-2l-simple/top` expone sus aperturas con tipo y
  medidas, sin ninguna que no haya producido geometría, y `Document::validate` lo acepta.» (`07:244-245`)
- **S9 · `G-IMP-04`** — «Los 16 artefactos pasan a `parsed`, y las 25 capas Gerber que ya lo estaban no
  mueven un solo `points`.» (`07:257-258`) — con la corrección de dueño de L3: de esos 16, ocho se caen
  en el **lector** por macros `%AM`, seis al **componer**, y dos por arcos `G02/G75`.
- **S10 · `G-IMP-07`** — «Un archivo Gerber de taladro importa con el mismo número de agujeros que su
  equivalente Excellon, o se rechaza nombrando el constructo que no se puede leer (nunca con
  «reconocido pero sin geometría»).» (`07:257-258`)
- **S11** — El oráculo deja de llamar «rechazo del lector» a lo que rechaza el kernel: `RefusesTop` hoy
  agrupa tres causas distintas y nombra mal dos de ellas (`cam-app/tests/parity_operations.rs`). Origen:
  hallazgo de L3; sin esto el instrumento sigue mintiendo sobre la causa mientras se arreglan las causas.

## Tasks

- **T0 · S11** — El veredicto del oráculo distingue rechazo de `parse` de rechazo al componer, con el
  código de error que lo prueba. Route: writer. Commit: sí.
- **T1 · O3, S1–S3** — `G-IMP-02`, `G-IMP-08`, `G-IMP-01`. Riesgo item 3 (contratos que otros consumen).
  Surfaces: `cam-import/src/{folder.rs,lib.rs}`, `cam-gerber/src/lib.rs`. Route: writer. Commit: sí.
- **T2 · O4, S4–S6** — `G-IMP-09`, `G-IMP-10`, `G-IMP-03`. Riesgo item 3; `G-IMP-09` además item 6.
  Surfaces: `cam-excellon/src/lib.rs`, `cam-gerber/src/lib.rs` (vía `G-IMP-03`). Route: writer. Commit: sí.
- **T3 · O5, S7–S8** — `G-IMP-05`, `G-IMP-06`. Toca `LayerRole` y `cam-model`. Route: writer. Commit: sí.
  Surfaces: `cam-import/src/folder.rs`, `cam-model/src/lib.rs`.
- **T4 · O6, S9–S10** — `G-IMP-04`, `G-IMP-07`. Depende de T1 para `G-IMP-07`; `G-IMP-04` es el núcleo
  booleano. Riesgo item 3; `G-IMP-07` además item 6. Surfaces: `cam-geom/src/boolean.rs`,
  `cam-import/src/folder.rs`. Route: writer. Commit: sí.

## Log

- **L1** — «haremos todo, elige tu el mejor orden» (2026-12-12), tras pedir el estado de Engram y ODD.
  Autoriza ejecutar las 34 olas del roadmap de 138; el orden elegido pone Tramo 1 inmediatamente después
  del Tramo 0.
- **L2** — Por qué este tramo es el cuello de botella: el oráculo de O1 (ficha 140) midió que el
  aislamiento no tiene número en ningún board del corpus. Tres boards se caen por el lector
  (`kicad-4l-pours`, `substitute-eagle`, `substitute-easyeda`) y tres por la operación. Mientras eso
  siga así, `G-IMP-*` no puede cerrarse «como FlatCAM mide» y el Tramo 3 no tiene programa que comparar.
- **L3** — Corrección de atribución antes de escribir una línea (exploración con evidencia
  `path:line`): el roadmap y el oráculo dicen «rechazo del lector» para los tres `top`, y **no es el
  mismo caso**. (a) `kicad-4l-pours/top.gbr`: rechazo real de `parse` — su macro `FreePoly0` cierra con
  `,$1*%`, rotación 180 ≠ 0, y `no_rotation` devuelve `Unsupported` (`cam-gerber/src/lib.rs:1653-1666`,
  llamado `:1719`). Lo cubre `G-IMP-03` (T2), verbatim. (b) `substitute-eagle/top.gbr`: `parse` **pasa**
  (marcos `C`/`R`/`O`, sin `%AM`); se cae al componer la imagen con «revisits a piece». (c)
  `substitute-easyeda/top.gbr`: `parse` también pasa; se cae al componer, pero por **otra** causa —
  `unclassifiable sliver` en el comando 837. (b) y (c) no están nombrados en ninguna línea de O3–O6: sólo
  los cubre `G-IMP-04` en agregado, y el título de ese gap dice «the arrangement revisits a piece», que
  no describe ni a los 16 artefactos (ocho son rechazo de macro en el lector) ni al caso easyeda. La
  ficha no hereda esa atribución: T0 corrige el veredicto del oráculo y S9 lleva el desglose 8/6/2.
- **L4** — Decisiones de orden dentro del tramo: T1, T2 y T3 tocan crates distintas y pueden ir en
  carriles paralelos; T4 espera a T1 (`G-IMP-07` se construye sobre la entrada documental) y es la única
  que toca el núcleo booleano. T0 no depende de nada y entra primero porque corrige la etiqueta con la
  que se van a juzgar los otros cuatro.
- **L5** — Decisión sobre el tercer inciso de S3 (`%ADD10P` con área dentro de 1e-3 del de FlatCAM
  «para el mismo archivo»): **no existe ese archivo en el repositorio** — los 48 Gerbers del corpus usan
  C/R/O o macros, y `fixtures/baseline/*.json` no tiene medición de una apertura `P`. Se elige la
  lectura honesta: el archivo `%ADD10P` debe importar `parsed` sin aviso, con la geometría que construye
  la referencia (vértices en 2πi/n, radio `diam/2`, rotada por los grados declarados, que es lo que hace
  `_add_flash_to_buffers` de FlatCAM) y área igual a la suma analítica; la comparación ε 1e-3 contra un
  número commiteado de FlatCAM se queda sobre el artefacto del corpus que sí lo tiene. Se descartaron
  agregar el fixture y re-medir (este host no tiene FlatCAM-Plus 1.3.6 sobre Python 3.14.4, así que su
  número sería otro baseline, que es lo que el propio README de baselines prohíbe) y diferir el inciso.
  Hallazgo abierto para el dueño del corpus: falta un artefacto `%ADD10P` en `fixtures/corpus/`.
- **L6** — Corrección de documentación en la misma unidad, por la misma regla que el código: la página de
  `board-import` describe sólo la entrada por carpeta y las filas C-IMP-04/05/06/08 de `02` subestiman
  el lector después de O3 (`%FSTAX`, `G70`/`G71`, bloque FS/MO combinado, apertura `P`).
- **L7** — Fuera de la unidad, y por eso queda dicho: el gesto de UI para abrir un archivo suelto (el
  diálogo vive en `src/routes/workbench/+page.svelte` con su test; el backend ya no necesita cambios) y
  el comando de `cam-cli` para importar un archivo, que sigue siendo sólo por carpeta.
- **L8 — corrige a L3 y deja en duda el reparto 8/6/2 de S9.** T0 hizo lo que tenía que hacer y midió lo
  que yo había inferido: **ningún board del corpus se cae hoy en `parse`.** Los tres `top` se rechazan al
  **componer la imagen**. `parse` no evalúa macros (`parse_am` sólo las guarda), `macro_region` y
  `no_rotation` sólo se alcanzan desde el constructor de imagen (`cam-gerber/src/lib.rs:767`, `:1831`), y
  el error al construir la forma de un flash se empuja a `skipped` en vez de propagarse (`:795-805`). El
  rechazo real de `kicad-4l-pours/top` es el mismo que el de eagle — encadenar «revisits a piece», en el
  comando 20150 — no la rotación de su macro. Consecuencia para T2: aceptar 180° convierte un `skipped`
  en geometría, o sea que `G-IMP-03` (533 anillos) **no se cierra sólo con eso**: el bloqueo observado es
  el booleano. Lo que queda del reparto 8/6/2 de S9 —que salió de `02:184-189`— hay que medirlo antes de
  usarlo como criterio: al menos su parte de «ocho por macros en el lector» no se sostiene con este
  código. El veredicto por etapa está commiteado en `049de11` y es ahora el instrumento que lo mide.
