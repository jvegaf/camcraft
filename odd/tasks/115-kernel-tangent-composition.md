# 115 — El motor de conjuntos no compone trazos con tapas coincidentes

El trazo de un arco (114) es geométricamente exacto y el lector ya lo emite, pero al componer una capa el motor de conjuntos lo rechaza o lo encadena mal: `kicad-4l-pours/outline` y `substitute-eagle/outline` pasan de `parsed` a `refused`, y `kicad-2l-simple/outline` pasa de 8 polígonos / 10.26 mm² a 2 / 1210.59 mm². Esta ficha arregla el motor, no la geometría.

## Surfaces

- `src-tauri/crates/cam-geom/src/boolean.rs`
- `src-tauri/crates/cam-geom/src/intersect.rs`
- `src-tauri/crates/cam-geom/tests/`
- `src-tauri/crates/cam-geom/src/tolerance.rs` (sólo si el arreglo lo exige)
- `src-tauri/crates/cam-gerber/src/lib.rs`, `src-tauri/crates/cam-gerber/tests/gerber.rs`
- `fixtures/corpus/*/parity.json`
- `docs/GAPS_CAMCRAFT.md`
- `odd/tasks/115-kernel-tangent-composition.md`, `odd/tasks/INDEX.md`

## Specs

- **S1 (owner, verbatim).** «arranca con g1.1» y, ante el rojo del gate, «Mantener el arco y arreglar el motor».
- **S2 (lo medido, verbatim).** `kicad-4l-pours/outline` y `substitute-eagle/outline`: de `parsed` (8 y 20 polígonos) a `refused`. `kicad-2l-simple/outline`: de 8 polígonos / 10.26068583471009 mm² a 2 / 1210.5941363831857 mm². `cargo test -p cam-geom --test parity` falla en `parity.rs:368`.
- **S3 (no se debilita la prueba para pasar).** No se sube `epsilon`, no se afloja una aserción, no se saltea una capa y no se re-pinea un número sin explicación geométrica. Una capa que cambie de número se justifica o no se acepta; el criterio de cierre es que las tres capas de outline vuelvan a medir lo que el lector construye.
- **S4 (la geometría del arco no se toca).** El barrido de 114 queda como está y sus 6 tests siguen verdes. La única excepción es el hueco de guarda que este documento registra en T4.
- **S5 (nada se aproxima).** Ni el motor ni el lector reemplazan una forma por otra más simple para evitar el problema.
- **S6 (no regresión).** Las otras cuatro placas del corpus conservan sus números, `cargo test` del workspace queda verde y `./scripts/check.sh` también.

## Tasks

| ID  | Tarea                                                                                                                                                                                            | Specs      | Ruta   | Commit    |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------- | ------ | --------- |
| T1  | Experimento confirmatorio: un test que une un `arc_stroke` con un `capsule` que arranca en su punto final, más el control con el diámetro 0.1 % distinto, para separar coincidencia de tangencia | S2, S5     | worker | `T1ROC` |
| T2  | El arreglo que T1 confirme, en el motor, con el test de T1 como RED y las otras cuatro placas como PRESERVE                                                                                      | S2, S3, S5 | worker | pendiente |
| T3  | Corpus: las tres capas de outline vuelven a medir lo que el lector construye; re-pin deliberado y justificado de lo que cambie legítimamente, con `cargo test -p cam-geom --test parity` verde   | S2, S3     | worker | pendiente |
| T4  | El hueco de guarda del barrido: `R · sin(sweep/2) ≥ r` además de `R > r`, rechazado por nombre cuando la cuerda es menor que el diámetro y el contorno se auto-intersecta                        | S4, S5     | worker | pendiente |
| T5  | Cierre: `docs/GAPS_CAMCRAFT.md` actualizado con lo medido, el arnés de paridad arreglado, gate completo verde y verificador independiente                                                        | S3, S6     | worker | pendiente |

## Log

- **L1 (pedido del owner, verbatim).** «arranca con g1.1»; ante el rojo del gate por los dos commits del arco, eligió «Mantener el arco y arreglar el motor».
- **L2 (diagnóstico, 2026-11-28).** Los dos modos de falla del motor: «the arrangement is finer than the tolerance can resolve» (`boolean.rs:720`, `:2602`, disparado por `samples.is_empty()` cuando ninguna sonda escapa de una banda de `epsilon`), y «the arrangement revisits a piece» (`boolean.rs:866-871`, un fallo de emparejamiento en `assemble`, no numérico). `epsilon` es `1e-6` fijo en milímetros (`tolerance.rs:44-54`), no derivado del tamaño, y el paso de sonda es `max(L·1e-5, 1e-9)` con cinco intentos (`boolean.rs:46-55`), así que ninguna pieza menor a ~6 µm junto a otra frontera puede clasificarse. La causa probable del caso nuevo: las tapas del `arc_stroke` son **los mismos círculos** que las tapas de los `capsule` vecinos (mismo centro = el punto Gerber compartido, mismo radio = apertura/2), y en dos de las cuatro uniones la curvatura tiene el mismo signo, así que el desempate de `angular_key` (`:1206-1228`) no puede ordenar el par; `dedup_pieces` (`:2608-2612`) se queda con una copia por orden de iteración y deja vértices sin cerrar. La firma de área lo respalda: 1210.59 mm² son dos lazos de escala de contorno mal encadenados, no un error de radio. El propio archivo advierte de esta debilidad en `:1196-1215` («ordering such a pair by its index alone chains a hairpin that walks the same piece twice»). Antecedentes en el árbol: `odd/tasks/034-c1-booleans.md:153` (discos osculadores) y `odd/tasks/061-e1-4-gerber.md:159` (pieza de 2.8 µm + `dedup_pieces`).
- **L3 (segundo defecto, del mismo análisis).** La guarda del barrido sólo exige `R > r`. La forma de cuatro arcos también necesita que las tapas no se choquen, `2·R·sin(|sweep|/2) ≥ 2·r`; con `R·sin(|sweep|/2) < r` el lazo se auto-intersecta cerca del lado interno. El corpus no lo ejercita (todas sus cuerdas superan el diámetro) pero es un rechazo que falta, no una aproximación: T4.
- **L5 (T1 refutó la forma mínima, 2026-11-28).** El experimento de dos operandos pasa en el kernel de hoy (`src-tauri/crates/cam-geom/tests/boolean_coincident_caps.rs`, 2 tests verdes, área analítica exacta): un par de tapas coincidentes, y también uno casi coincidente, se unen sin problema. Así que la coincidencia sola no es la causa; el fallo necesita la imagen acumulada de la capa, no un par aislado. Y apareció la explicación del tercer caso, en el propio instrumento: `scripts/parity/measure/src/main.rs:94-101` documenta que el campo de área **suma** las fronteras y por eso «un contorno de placa lee como aproximadamente el doble de su área encerrada». `kicad-2l-simple/outline` pasando de 8 polígonos / 10.26 mm² a 2 / 1210.59 mm² es el anillo correcto (605 mm² por frontera), no una regresión: el golden viejo medía fragmentos porque los arcos se tiraban. Se re-pinea con esa justificación. Quedan como problema real los dos `refused`, y falta capturar sus mensajes exactos.
- **L4 (decisiones).** (a) El arreglo va al motor, no al lector: la geometría es correcta y el caso es legítimo. (b) El arnés de paridad estaba roto (`scripts/parity/measure/Cargo.toml` apuntaba a `../../../crates/cam-*`, que no existe desde `scripts/parity/measure/`) y se arregla acá: sin eso, ni este arreglo ni ninguno se puede medir. (c) Nada de `master` se pushea hasta que el gate esté verde: los commits del arco (`8ca9450`, `7e2ccde`) quedan locales y el estado publicado sigue sano. (d) `Risk: item 3` — el arreglo cambia el motor que consumen todas las operaciones, y cambia lo que se mide del corpus; lleva verificador independiente.
