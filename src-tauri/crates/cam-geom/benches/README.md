# cam-geom benchmarks (W1c / E0.7)

Benchmarks Criterion para operaciones representativas del kernel geométrico.

## Ejecutar

Desde la raíz del repositorio:

```bash
cargo bench -p cam-geom --bench kernel
```

Criterion compila el bench con el perfil `bench` (optimizado) por su cuenta: no hace falta pasar
`--release`. Los benches del kernel son sintéticos —dos rectángulos que se unen y un círculo que se
desplaza— así que no leen el corpus ni necesitan fixtures; si un bench nuevo los necesitara, tiene que
traerlos él mismo o quedarse `#[ignore]` como el resto de las mediciones caras.

## Baseline guardado

El baseline comprometido vive en `src-tauri/crates/cam-geom/benches/baselines/criterion/`, un
directorio `committed/` por bench, con los datos de Criterion (`estimates.json`, `sample.json`,
`tukey.json`). Cubre los dos benches declarados en el `criterion_group!` de `kernel.rs`:
`geom/combine_union_rect_overlap` y `geom/offset_circle`.

Es un tiempo **absoluto** medido en el host de referencia (el i7-10875H de 16 CPUs que declara
`check_regression.sh`), por eso el arnés se niega a comparar en otro host.

### `--bless`: la única forma de escribir el baseline

```bash
./src-tauri/crates/cam-geom/benches/check_regression.sh --bless
```

Corre los benches en el host de referencia y copia `target/criterion/<bench>/new/` sobre
`baselines/criterion/<bench>/committed/` **en el lugar**, listando qué movió. No hay backup propio:
git lo es. Revisás con `git diff` y volvés atrás con
`git checkout -- src-tauri/crates/cam-geom/benches/baselines`. `--bless` mide, no compara: no es una
forma de poner verde un rojo.

### Un `--bless` de una sola corrida hornea el ruido de esa corrida

Una corrida de `--bless` deja como referencia el número de **esa** corrida, no el del bench. La
dispersión medida entre corridas del mismo binario contra los mismos baselines no es pareja:

| bench                             | tiempo medido | dispersión entre corridas |
| --------------------------------- | ------------- | ------------------------- |
| `geom/combine_union_rect_overlap` | ~83 µs        | ±5 % (9,8 % mín→máx)      |
| `geom/offset_circle`              | ~34 µs        | ±2 % (3,7 % mín→máx)      |

Un `--bless` de una corrida deja el baseline en un extremo de ese rango; la corrida siguiente mide el
otro extremo y el gate flapea al revés, con el baseline como culpable. Hoy los dos benches de
cam-geom miden muy por debajo de 1 ms, así que esa dispersión no decide el rojo —el arnés los imprime
como informativos, ver «Regresión»— pero un baseline que representa la mediana sigue siendo mejor
referencia que uno sacado de una corrida al azar.

### Re-pin serio: mediana de N corridas en el host de referencia

Un re-pin de verdad (cuando el costo esperado cambió, no para hacer pasar una corrida) es la
**mediana de N=3 corridas**, cada una entera, en el host de referencia y con la máquina quieta: sin
otros builds ni tests en paralelo. Se elige, por bench, la corrida cuya media sea la mediana de las
tres y se copian los tres JSON de **esa** corrida. No se promedian los números a mano: así el baseline
sigue siendo una medición real y reproducible.

Hay que guardar los JSON de cada corrida aparte porque Criterion rota `new/`: la corrida siguiente
pisa los de la anterior.

```bash
cargo bench -p cam-geom --bench kernel --no-run   # compilar antes, para que las 3 corridas midan
scratch="$(mktemp -d)"
# Todo el re-pin va en un subshell con `set -e`: si una corrida falla no se fotografía nada y el
# `exit 1` corta acá, sin llegar al paso que escribe `committed/`.
(
  set -euo pipefail
  for run in 1 2 3; do
    if ! TMPDIR=/var/tmp cargo bench -p cam-geom --bench kernel -- --noplot; then
      echo "corrida $run FALLÓ: no se fotografió nada de esta corrida y el re-pin se aborta." >&2
      echo "  target/criterion/<bench>/new/ no se regeneró, así que lo que hay ahí es la corrida anterior" >&2
      echo "  disfrazada de esta (la $((run - 1)) del re-pin, o la última previa si run = 1)." >&2
      echo "  Repetí desde la corrida $run: las fotos ya tomadas en $scratch son mediciones" >&2
      echo "  independientes y no hay que repetirlas. committed/ no se tocó." >&2
      exit 1
    fi
    for bench in target/criterion/geom_*; do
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
committed = Path("src-tauri/crates/cam-geom/benches/baselines/criterion")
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
)
```

La guarda es el **exit code de la corrida**, no un `target/criterion` limpio antes de cada una: un
directorio limpio sólo convierte el archivo viejo en archivo ausente, y la receta fallaría tarde y con
un mensaje que no nombra la corrida que falló. El código de salida sí distingue «no corrió» de «corrió
y murió a la mitad» — y en el segundo caso Criterion ya dejó `new/` frescos para los benches que
alcanzó a medir y viejos para el resto, así que fotografiar el directorio mezcla dos corridas en una
foto.

Una corrida que falla no regenera `new/`, así que la foto no sería de esta corrida sino de la
anterior: una mediana sobre corridas que no son independientes no reduce ruido, y el baseline quedaría
tan a merced de una corrida como con un `--bless` de una sola.

Después verificá con **dos** corridas seguidas de `check_regression.sh` (ver «Regresión»): los
bloqueantes tienen que quedar dentro del ±10 % en las dos. Si uno no queda, el re-pin fue prematuro:
decilo, no lo tapes.

No hay un parámetro `--runs` en `--bless`: la corrida triple, la foto por corrida y la elección de la
mediana son entre 40 y 60 líneas de shell y bookkeeping dentro de un arnés que hoy sólo mide y copia, y
esa maquinaria no se puede probar en `scripts/tests/ci-workflow.sh` (no hay minutos de bench ahí). Un
re-pin es un acto deliberado en el host de referencia, raro y caro; hacerlo `--bless --runs 3`
escondería el costo triple detrás de una bandera.

## Regresión

`check_regression.sh` restaura el baseline comprometido en `target/criterion/` —la raíz de workspace,
que es donde cargo lo lee— y compara:

```bash
./src-tauri/crates/cam-geom/benches/check_regression.sh
```

El script resuelve la raíz del repositorio a partir de su propia ruta, así que funciona desde cualquier
directorio de trabajo. Antes de correr comprueba que cada `bench_function` de `kernel.rs` tenga su
baseline `committed` y falla si falta alguno.

Criterion sale con código `0` aunque imprima «Performance has regressed», así que el script lee la
línea `change: [low mid high]` que Criterion imprime para cada bench y termina distinto de `0` cuando
el cambio medido (el valor `mid`) supera el umbral. El umbral es **10 % de desaceleración relativa al
baseline**, por encima del ruido normal entre corridas y muy por debajo de la regresión de 3,4× que
este gate tiene que atrapar. Deciden sólo los benches que miden **1 ms o más**: uno que mide menos ya
es informativo (la dispersión entre corridas haría flapear cualquier umbral), así que se imprime con
su `change:` y no decide el rojo. La regla sale del `time:` medido, no de una lista de nombres. Hoy
los dos benches de cam-geom están bajo 1 ms, así que el gate mide e informa pero no bloquea por
ellos. La salida dice contra qué baseline comparó, qué benches cubre y con qué umbral; el mensaje de
fallo nombra el bench, el baseline, el umbral y el cambio medido.

Cualquier argumento extra se pasa a Criterion, por ejemplo `--noplot`.
