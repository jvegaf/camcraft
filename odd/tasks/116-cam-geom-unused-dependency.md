# 116 — dos dependencias que ya no se usan: `cam-geom` y `cam-gerber` conservan `cam-units`

`cargo check --workspace` emite `warning: unused dependency cam-units` sobre
`src-tauri/crates/cam-geom/Cargo.toml:10` y, del mismo origen, sobre
`src-tauri/crates/cam-gerber/Cargo.toml:11`. Ninguno de los dos crates menciona `cam_units` fuera de un
comentario: es residuo del revert de la [tarea 114](114-gerber-arc-stroke.md) (`b532cff`), que se quedó
con los manifiestos como estaban. Estado: `delivered` — T1 en `74fbd59` (cam-geom y el bullet del comentario
de módulo) y T3 en `f079884` (cam-gerber), verificados por un verificador independiente sobre copias
scratch de ambos commits; `cargo check --workspace` ya no emite ningún `unused dependency cam-units`.

- `src-tauri/crates/cam-geom/Cargo.toml`
- `src-tauri/crates/cam-geom/src/lib.rs`
- `src-tauri/crates/cam-gerber/Cargo.toml`
- `Cargo.lock`
- `odd/tasks/116-cam-geom-unused-dependency.md`
- `odd/tasks/INDEX.md`

## Surfaces

- `src-tauri/crates/cam-geom/Cargo.toml`
- `src-tauri/crates/cam-geom/src/lib.rs`
- `src-tauri/crates/cam-gerber/Cargo.toml`
- `Cargo.lock`
- `odd/tasks/116-cam-geom-unused-dependency.md`
- `odd/tasks/INDEX.md`

## Specs

- **S1 (mandato del owner, verbatim).** Ante la pregunta de qué hacer con el warning, el owner eligió
  la opción **«Abrir ficha chica y limpiarlo»**, descrita así:

  ```text
  Nueva tarea ODD (una línea de Cargo.toml + comentario de doc), con verificador independiente por ser cambio de dependencias.
  ```

  El alcance es exactamente eso: **una línea de manifiesto y el comentario de doc que la menciona**.
  No es una revisión de dependencias del workspace ni una limpieza de los demás crates.

- **S2 (el warning se reproduce, y la ausencia de consumidores se prueba).** Antes de tocar nada,
  `cargo check --workspace` tiene que imprimir el warning con el nombre de la dependencia y el archivo
  que lo causa, y una búsqueda de `cam_units` en `cam-geom` tiene que mostrar que el único resto es el
  enlace del comentario de módulo en `src/lib.rs`, sin ningún `use`, tipo o llamada. Un warning que no
  se reproduce no se arregla «por las dudas».

- **S3 (la dependencia se va y el comentario deja de apuntar a un crate ausente).** Se elimina
  `cam-units.workspace = true` de `[dependencies]` y se reescribe el bullet del comentario de módulo
  que hoy dice ``per [`cam_units`]`` para que nombre la unidad sin ser un enlace intra-doc a un crate
  que ya no está. El resultado tiene que sostener dos cosas a la vez: `cargo check --workspace` sin
  el warning, y `cargo doc -p cam-geom --no-deps` sin `unresolved link`. Quitar la dependencia dejando
  el enlace roto no es el arreglo.

- **S4 (nada más se mueve).** La API pública de `cam-geom` y su comportamiento no cambian: ningún
  consumidor del workspace deja de compilar y la suite Rust sigue verde
  (`cargo test --workspace --exclude cam-ui --exclude cam-desktop`, además de
  `cargo test --manifest-path src-tauri/Cargo.toml`). `./scripts/check.sh` termina en `0`.

- **S5 (el registro queda completo).** El `## Tasks` de esta ficha lleva el commit que contiene cada
  cambio, el estado pasa a `delivered`, las filas del `INDEX.md` apuntan a ese commit, y queda la
  memoria de Engram con `topic_key` `camcraft/cam-geom-unused-dependency`, como exige
  `./scripts/check-records.sh` para una tarea entregada.

- **S6 (segundo mandato del owner, verbatim).** Reportado el residuo hermano de `cam-gerber`, el owner
  respondió:

  ```text
  si no lo usa no debe declararlo
  ```

  Es una regla, no un caso suelto: **todo crate que declare `cam-units` tiene que usarlo**. El
  entregable de S6 es que la regla se cumpla y se demuestre — no sólo que `cam-gerber` compile. Un
  barrido que enumere los crates que declaran `cam-units` y cuente los usos reales de cada uno tiene
  que dejar exactamente un crate sin usos (ninguno, tras el arreglo), y el warning de
  `unused dependency cam-units` no puede sobrevivir en ninguna corrida de `cargo check --workspace`.
  La regla se aplica a `cam-units`; no autoriza una revisión de las demás dependencias del workspace.

## Tasks

| ID  | Tarea                                                                                                                                                                                   | Specs      | Ruta   | Commit    |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- | ------ | --------- |
| T1  | Reproducir el warning, borrar la línea del manifiesto, arreglar el comentario de doc para que no quede un enlace roto, y devolver la evidencia RED/GREEN de `cargo check` y `cargo doc` | S2, S3, S4 | worker | `74fbd59` |
| T2  | Registro y cierre: fila del `INDEX.md`, estado de la ficha, commit y memoria de Engram                                                                                                  | S5         | parent | —         |
| T3  | Aplicar la regla del owner a `cam-gerber`: barrido de los crates que declaran `cam-units`, quitar la declaración sin usos, y devolver la prueba de que no queda ninguna                 | S6         | worker | `f079884` |

## Log

- **L1 (pedido del owner, verbatim).** Tras la verificación de cierre de 114/115, el padre reportó el
  warning de `cargo check` y preguntó cómo tratarlo; el owner eligió «Abrir ficha chica y limpiarlo»,
  «Nueva tarea ODD (una línea de Cargo.toml + comentario de doc), con verificador independiente por ser
  cambio de dependencias.».
- **L2 (evidencia de partida, medida por el padre).** `cargo check --workspace` imprime
  `warning: unused dependency cam-units --> src-tauri/crates/cam-geom/Cargo.toml:10:1` y
  `warning: cam-geom (manifest) generated 1 warning`. `grep -rn cam_units src-tauri/crates/cam-geom/src`
  devuelve una única línea, `src/lib.rs:6`, que es el enlace intra-doc del comentario de módulo. El
  origen es el revert `b532cff` de la tarea 114, que se quedó con el manifiesto como estaba.
- **L3 (riesgo declarado).** La línea de riesgo de esta tarea nombra el ítem 5 (dependencias), y por eso
  la entrega lleva un `gentle-ai-verify` independiente además del spot check del padre, aunque el cambio
  sea de una línea.
- **L4 (T1 entregado, 2026-11-29).** `74fbd59` quita `cam-units` de `cam-geom`, reescribe el bullet del
  comentario de módulo y deja que cargo ajuste `Cargo.lock`. RED observado de las dos mitades: el
  warning de manifiesto, y `unresolved link to cam_units --> src/lib.rs:6:58` en cuanto la dependencia
  desaparece con el enlace todavía puesto. GREEN: `cargo doc -p cam-geom --no-deps` sin `unresolved
  link`, `cargo check --workspace` sin el warning de `cam-geom`, 1131 tests de workspace y 27 del
  manifiesto de `src-tauri` en verde. Al correr el gate después del commit aparece el residuo hermano:
  `cam-gerber` declara `cam-units` en `Cargo.toml:11` y no lo usa en ninguna parte.
- **L5 (segundo mandato del owner, verbatim).** Reportado ese residuo como decisión aparte, el owner
  respondió:

  ```text
  si no lo usa no debe declararlo
  ```

  El padre barrió el workspace antes de tocar nada: de los 20 crates que declaran `cam-units`, 19 tienen
  usos reales (`use`, tipos o llamadas en `src`, `tests` o `benches`) y **sólo `cam-gerber` no tiene
  ninguno**. Eso convierte la respuesta del owner en S6 y en T3, y deja el alcance cerrado a ese crate.
- **L6 (T3 entregado y cierre, 2026-11-29).** `f079884` quita `cam-units` de `cam-gerber`. El RED se
  observó antes de tocar el manifiesto
  (`warning: unused dependency cam-units --> src-tauri/crates/cam-gerber/Cargo.toml:11:1`, el único
  emisor que quedaba tras `74fbd59`), y la trampa del enlace intra-doc se descartó leyendo el código:
  `cam-gerber` no cita `cam_units` en ningún comentario, así que no hay enlace que romper. El barrido
  correcto —por directorio de manifiesto, no por líneas de grep— da **16 crates y 18 líneas** antes
  (tres crates lo declaran también como dev-dependency) y **15 crates después**, todos con usos: la
  cifra «20 crates» de L5 era un artefacto de conteo de líneas que incluía la entrada de
  `[workspace.dependencies]` y el `name = "cam-units"` del propio crate. La regla de S6 se cumple y se
  demuestra; `cargo doc -p cam-gerber --no-deps` no emite `unresolved link`, 1131 tests de workspace y
  27 del manifiesto de `src-tauri` siguen en verde, y el `Cargo.lock` sólo pierde la entrada de
  `cam-gerber` (el paquete `cam-units` sigue resolviéndose para los 15 crates que lo usan). La fila del
  `INDEX.md` pasa a `delivered` con `f079884`, y la memoria de Engram (`camcraft/cam-geom-unused-dependency`)
  queda escrita, que es lo que `./scripts/check-records.sh` exige antes de declarar la entrega.
- **L7 (verificación independiente y una corrección de conteo).** El verificador independiente dio
  **S2, S3 y S4 pass** sobre `74fbd59` y **S6 pass** (más S4 re-chequeado) sobre `f079884`, en copias
  scratch (`git archive`, `CARGO_TARGET_DIR` nuevo, `env -i`): sin `unused dependency` en todo el
  workspace, sin `unresolved link` ni warnings nuevos en `cargo doc`, `Cargo.lock` con una sola línea
  menos por crate, 1131 tests de workspace y 27 del manifiesto en verde. Corrección: L6 dice «18 líneas»
  antes y el barrido correcto da **19** (16 crates: 13 de una línea más los 3 que declaran en
  `[dependencies]` y `[dev-dependencies]`); después son **18 líneas en 15 crates**, que es lo que L6 ya
  decía. La cifra equivocada también quedó en el mensaje de `f079884`, que no se reescribe: se corrige acá
  y queda dicho. Las cuentas de crates, el crate sin usos y el cumplimiento de S6 no cambian.
