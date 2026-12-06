# 127 — el gate de `cam-geom` ya no puede ponerse en rojo, y esconde un 6,6×

Dos hechos medidos el 2026-12-06, cuando se portó el arnés de `cam-ops` a `cam-geom`: sus dos únicos
benches miden **< 1 ms**, así que la regla de escala los declara informativos y **el gate no puede
fallar**. Y uno de ellos, `geom/combine_union_rect_overlap`, mide **82,7 µs contra un baseline de
~12,5 µs**: **6,6× más lento**, +561 %. El arnés viejo tampoco lo mostraba, porque nadie despachaba
`bench`. Estado: `open`.

- `src-tauri/crates/cam-geom/benches/check_regression.sh`
- `src-tauri/crates/cam-geom/benches/toolpaths.rs`
- `src-tauri/crates/cam-geom/benches/baselines/criterion/`
- `src-tauri/crates/cam-geom/benches/README.md`
- `src-tauri/crates/cam-geom/src/`
- `odd/tasks/127-cam-geom-bench-blind.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src-tauri/crates/cam-geom/benches/` — el arnés, el fuente de benches y los baselines commiteados
- `src-tauri/crates/cam-geom/src/` — sólo si la medición localiza una regresión real
- `odd/tasks/127-cam-geom-bench-blind.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (el gate no puede fallar, medido).** Después de portar el patrón de `cam-ops` (PR #26), los dos
  benches de `cam-geom` quedan por debajo de 1 ms y por lo tanto en la rama **informativa**: se miden y
  se imprimen, pero **ninguno puede poner el gate en rojo**. La regla es correcta (un 10 % sobre 83 µs
  es ruido del host), pero el resultado es que `cam-geom` pasó de gate a reporte y nadie lo decidió
  explícitamente.
- **S2 (la dispersión que justifica la regla, medida en este crate).** Tres corridas del mismo binario:
  `combine_union_rect_overlap` 78,5 / 84,1 / 86,2 µs (**9,8 % mín→máx**), `offset_circle` 34,3 / 35,3 /
  34,1 µs (**3,7 %**). Es la evidencia que quedó en el comentario del arnés y en su README.
- **S3 (la regresión que el gate no ve).** Contra los baselines commiteados:
  `geom/combine_union_rect_overlap` mide 82,7 µs con `change: [+554,78 % +561,75 % +568,28 %]` —
  **6,6× su baseline** (~12,5 µs) — y `geom/offset_circle` mide 35,8 µs con
  `change: [−93,964 % −93,845 % −93,732 %]` — **16× más rápido** que su baseline (~582 µs). Los dos
  baselines se pinnearon en otro momento y el código se movió en direcciones opuestas; **una mejora de
  16× al lado de un retroceso de 6,6× es la firma de un cambio compartido**, no de dos casualidades.
  Antes de repinnear hay que decir cuál de los dos es real.
- **S4 (repinnear sin mirar esconde la respuesta).** Repinnear `combine_union` a 82,7 µs lo convierte en
  la referencia nueva y borra la única evidencia visible de que algo se hizo 6,6× más lento. La decisión
  de repinnear sólo vale **después** de medir qué commit movió cada bench, y el registro de por qué el
  baseline cambió tiene que quedar escrito (el repo ya cerró [122](122-arrangement-fallback-cost.md) y
  [123](123-coincident-disc-material-loss.md) con ese criterio: un número viejo se documenta, no se
  pisa).
- **S5 (un gate que puede fallar necesita un bench de escala de milisegundos).** Para que `cam-geom`
  vuelva a bloquear algo hace falta un bench cuyo **tiempo medido esté por encima de 1 ms**: hoy ninguno
  lo está. Bajarlo de umbral no es una opción —la evidencia de S2 dice que ahí no hay señal—, así que el
  bench tiene que crecer en trabajo real (una entrada del corpus, no un rectángulo sintético) hasta
  cruzar la escala, y su dispersión medida tiene que quedar documentada como la de los demás.
- **S6 (cierre con evidencia).** Cada bench con su tiempo por commit en la tabla del documento; la
  decisión de arreglar o repinnear tomada con esos números; cualquier re-pin hecho con la receta del
  README (**mediana de tres corridas** en el host de referencia, con el chequeo de exit code por
  corrida); el arnés con al menos un bench bloqueante y verde; y verificador independiente.

## Cómo arrancar (lo que no hay que re-derivar)

- **Host de referencia:** `i7-10875H`, 16 CPUs. El arnés **se niega a comparar** en otro host
  (`check_regression.sh --check-host`); cualquier medición fuera de él no sirve para decidir. Usar
  `TMPDIR=/var/tmp` para builds fríos: `/tmp` es tmpfs de 16 G en esta máquina y se llena.
- **Correr los benches de `cam-geom`:**
  `TMPDIR=/var/tmp cargo bench -p cam-geom --bench toolpaths -- --noplot`
- **Un solo bench:** agregar el filtro como argumento posicional de Criterion, después de `--`
  (`... -- --noplot combine_union`).
- **Medir en un commit viejo sin ensuciar el árbol:** `git worktree add /tmp/wt-<sha> <sha>` y correr ahí;
  borrar con `git worktree remove /tmp/wt-<sha>`.
- **Qué commit pinnó cada baseline:**
  `git log --oneline -3 -- src-tauri/crates/cam-geom/benches/baselines/criterion/geom_combine_union_rect_overlap`
- **Comparar contra el baseline:** `bash src-tauri/crates/cam-geom/benches/check_regression.sh`
  (modo compare, umbral 10 % desde 1 ms; debajo de 1 ms imprime `[informational]` con su `change:`).
- **Re-pinnear (sólo después de T1 y T2):** la receta está en
  `src-tauri/crates/cam-geom/benches/README.md` — `--bless` copia en el lugar con git como rollback, y un
  re-pin serio es **mediana de tres corridas** con el chequeo de exit code por corrida.

## Tasks

| ID  | Tarea                                                                                                                                | Specs  | Ruta   | Commit |
| --- | ------------------------------------------------------------------------------------------------------------------------------------ | ------ | ------ | ------ |
| T1  | Localizar el movimiento: medir los dos benches en el commit que pinnearon los baselines, en el padre del cambio sospechoso y en HEAD | S3     | worker | —      |
| T2  | Decidir con la tabla delante: restaurar el rendimiento perdido, o repinnear dejando escrito por qué el número viejo no vale          | S3, S4 | worker | —      |
| T3  | Dar a `cam-geom` un bench de escala de milisegundos con entrada realista, y medir su dispersión                                      | S5     | worker | —      |
| T4  | Cierre: baselines por mediana de 3, arnés verde con un bench bloqueante, documento e INDEX, verificador independiente                | S1, S6 | parent | —      |

## Log

- **L1 (pedido del owner, verbatim).** «crea una nueva tarea para solucionar esos dos temas», y después
  «pero solo creala». Los dos temas son los que quedaron abiertos al cerrar el trabajo del gate de
  rendimiento (PRs #17 a #26).
- **L2 (de dónde salen los dos temas).** El port del arnés de `cam-ops` a `cam-geom` (PR #26) terminó con
  una tabla de mediciones que mostró las dos cosas juntas: los dos benches por debajo de 1 ms —o sea
  informativos por la regla de escala que el propio PR introdujo— y `combine_union_rect_overlap` a
  **+561 %** de su baseline commiteado. El PR dejó las dos anotadas en su cuerpo y no las tocó, a
  propósito: repinnear ahí habría escondido la única señal de la regresión.
- **L3 (por qué no se arregla acá mismo).** Localizar qué commit movió cada bench exige correr builds y
  benches en commits viejos del workspace, con el corpus; no es un ajuste de configuración y no debería
  compartir PR con el port que ya está mergeado. El documento se abre ahora para que la evidencia no se
  pierda y la decisión se tome con números, no con la memoria de quien la escribió.
