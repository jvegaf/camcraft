# cam-ops benchmarks (W1c / E0.7)

Benchmarks Criterion para operaciones de toolpath representativas.

## Ejecutar

Desde la raíz del repositorio:

```bash
cargo bench -p cam-ops --bench toolpaths
```

## Baseline guardado

El baseline comprometido vive en `src-tauri/crates/cam-ops/benches/baselines/criterion/`, un directorio `committed/` por bench, con los datos de Criterion (`estimates.json`, `sample.json`, `tukey.json`). Cubre todos los benches declarados en el `criterion_group!` de `toolpaths.rs`: los tres de toolpath, `ops/ncc_fill_rings`, los dos del índice y `ops/ncc_unite_corpus_large_plate` (la unión de cobre de la placa grande del corpus, que es donde se mide la clasificación por anidamiento de NCC).

Es un tiempo **absoluto** medido en el host de referencia (el i7-10875H de 16 CPUs que declara `check_regression.sh`), por eso el arnés se niega a comparar en otro host.

### `--bless`: la única forma de escribir el baseline

```bash
./src-tauri/crates/cam-ops/benches/check_regression.sh --bless
```

Corre los benches en el host de referencia y copia `target/criterion/<bench>/new/` sobre `baselines/criterion/<bench>/committed/` **en el lugar**, listando qué movió. No hay backup propio: git lo es. Revisás con `git diff` y volvés atrás con `git checkout -- src-tauri/crates/cam-ops/benches/baselines`. `--bless` mide, no compara: no es una forma de poner verde un rojo.

### Un `--bless` de una sola corrida hornea el ruido de esa corrida

Una corrida de `--bless` deja como referencia el número de **esa** corrida, no el del bench. La dispersión medida entre corridas del mismo binario contra los mismos baselines no es pareja:

| bench                              | tiempo medido | dispersión entre corridas |
| ---------------------------------- | ------------- | ------------------------- |
| `ops/drill_6_holes`                | 0,7 µs        | ±16 %                     |
| `ops/ncc_index_naive_aabb`         | 104 µs        | ±18 %                     |
| `ops/ncc_unite_corpus_large_plate` | 509 ms        | ±1 %                      |

Un `--bless` de una corrida dejó `ops/ncc_index_naive_aabb` pinneado en 104 µs y la corrida siguiente midió **+18 %** contra eso: el gate flapeó al revés, con el baseline como culpable. En los benches de microsegundos eso no decide el rojo —el arnés los imprime como informativos, ver «Regresión»— pero un baseline que representa la mediana sigue siendo mejor referencia que uno sacado de una corrida al azar.

### Re-pin serio: mediana de N corridas en el host de referencia

Un re-pin de verdad (cuando el costo esperado cambió, no para hacer pasar una corrida) es la **mediana de N=3 corridas**, cada una entera, en el host de referencia y con la máquina quieta: sin otros builds ni tests en paralelo. Se elige, por bench, la corrida cuya media sea la mediana de las tres y se copian los tres JSON de **esa** corrida. No se promedian los números a mano: así el baseline sigue siendo una medición real y reproducible.

Hay que guardar los JSON de cada corrida aparte porque Criterion rota `new/`: la corrida siguiente pisa los de la anterior.

```bash
cargo bench -p cam-ops --bench toolpaths --no-run   # compilar antes, para que las 3 corridas midan
scratch="$(mktemp -d)"
for run in 1 2 3; do
  TMPDIR=/var/tmp cargo bench -p cam-ops --bench toolpaths -- --noplot
  for bench in target/criterion/ops_*; do
    name="$(basename "$bench")"
    mkdir -p "$scratch/run$run/$name"
    cp "$bench"/new/{estimates,sample,tukey}.json "$scratch/run$run/$name/"
  done
done
# Por bench: media (ms) de cada corrida, la corrida mediana se copia EN EL LUGAR a committed/.
# Git sigue siendo el rollback: `git diff` revisa, `git checkout -- <baselines>` revierte.
python3 - "$scratch" <<'PY'
import json, shutil, statistics, sys
from pathlib import Path

scratch = Path(sys.argv[1])
committed = Path("src-tauri/crates/cam-ops/benches/baselines/criterion")
for run in (1, 2, 3):
    assert (scratch / f"run{run}").is_dir(), f"falta la foto de la corrida {run}"
for bench in sorted(p.name for p in (scratch / "run1").iterdir()):
    means = [
        json.loads((scratch / f"run{r}" / bench / "estimates.json").read_text())["mean"]["point_estimate"] / 1e6
        for r in (1, 2, 3)
    ]
    median = statistics.median(means)
    chosen = means.index(median) + 1
    for name in ("estimates", "sample", "tukey"):
        shutil.copyfile(scratch / f"run{chosen}" / bench / f"{name}.json", committed / bench / "committed" / f"{name}.json")
    print(f"{bench}: {[round(m, 6) for m in means]} ms -> corrida {chosen}")
PY
```

Después verificá con **dos** corridas seguidas de `check_regression.sh` (ver «Regresión»): los bloqueantes tienen que quedar dentro del ±10 % en las dos. Si uno no queda, el re-pin fue prematuro: decilo, no lo tapes.

No hay un parámetro `--runs` en `--bless`: la corrida triple, la foto por corrida y la elección de la mediana son entre 40 y 60 líneas de shell y bookkeeping dentro de un arnés que hoy sólo mide y copia, y esa maquinaria no se puede probar en `scripts/tests/ci-workflow.sh` (no hay minutos de bench ahí). Un re-pin es un acto deliberado en el host de referencia, raro y caro; hacerlo `--bless --runs 3` escondería el costo triple detrás de una bandera.

## Regresión

`check_regression.sh` restaura el baseline comprometido en `target/criterion/` —la raíz de workspace, que es donde cargo lo lee— y compara:

```bash
./src-tauri/crates/cam-ops/benches/check_regression.sh
```

El script resuelve la raíz del repositorio a partir de su propia ruta, así que funciona desde cualquier directorio de trabajo. Antes de correr comprueba que cada `bench_function` de `toolpaths.rs` tenga su baseline `committed` y falla si falta alguno.

Criterion sale con código `0` aunque imprima «Performance has regressed», así que el script lee la línea `change: [low mid high]` que Criterion imprime para cada bench y termina distinto de `0` cuando el cambio medido (el valor `mid`) supera el umbral. El umbral es **10 % de desaceleración relativa al baseline**, por encima del ruido normal entre corridas y muy por debajo de la regresión de 3,4× que este gate tiene que atrapar. Deciden sólo los benches que miden **1 ms o más**: uno que mide menos ya es informativo (la dispersión de ±18 % entre corridas haría flapear cualquier umbral), así que se imprime con su `change:` y no decide el rojo. La regla sale del `time:` medido, no de una lista de nombres. La salida dice contra qué baseline comparó, qué benches cubre y con qué umbral; el mensaje de fallo nombra el bench, el baseline, el umbral y el cambio medido.

Cualquier argumento extra se pasa a Criterion, por ejemplo `--noplot`.
