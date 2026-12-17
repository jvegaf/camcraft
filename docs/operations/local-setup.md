---
title: Puesta en marcha local
owner: TBD
sources:
  - justfile
  - package.json
  - .github/workflows/ci.yml
  - src-tauri/tauri.conf.json
  - scripts/check.sh
  - vite.config.js
  - Cargo.toml
  - src-tauri/Cargo.toml
verified: 0c19419
status: current
---

# Poner camcraft a funcionar en local

Objetivo: de un clon limpio a la ventana abierta, y a la suite en verde, en menos de 15 minutos.
Todo lo que sigue sale de `justfile`, `package.json`, `.github/workflows/ci.yml` y
`src-tauri/tauri.conf.json`; lo que el repositorio no declara se dice como no declarado.

Camcraft es una aplicación de escritorio Tauri 2: una interfaz Svelte que Vite sirve en el puerto
1420 y un binario Rust que abre la ventana (`src-tauri/tauri.conf.json:7-11`). No hay servidor ni
base de datos que levantar.

## Requisitos previos

| Requisito | Versión | Fuente |
|---|---|---|
| `just` | no declarada | `justfile` es el ejecutor de tareas; ninguna receta ni archivo del repo fija una versión |
| Node | 22 | `.github/workflows/ci.yml:209-212` (`node-version: 22`) |
| pnpm | 10 | `.github/workflows/ci.yml:204-207` (`version: 10`) |
| Rust | `stable`; `rust-version = "1.80"` en el workspace | `.github/workflows/ci.yml:284` (`dtolnay/rust-toolchain@stable`), `Cargo.toml:27` |
| Bibliotecas de sistema Linux (Tauri) | las que instala CI | `.github/workflows/ci.yml:272-282` |

El repositorio **no** declara `engines` en `package.json`, ni `.nvmrc`, ni `rust-toolchain.toml`:
las cifras de Node y pnpm de la tabla son las de CI, que es la única versión que el proyecto fija.

Las bibliotecas de sistema que CI instala antes de compilar, literales (`ci.yml:273-282`):

```bash
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev \
  libappindicator3-dev \
  librsvg2-dev \
  patchelf \
  libgtk-3-dev \
  libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev \
  lld
```

Windows y macOS: el repositorio no nombra sus requisitos (ni Xcode Command Line Tools ni
WebView2). No se enumeran aquí porque ninguna fuente del repo los dice.

> Inferred: `src-tauri/Cargo.toml:6` declara `edition = "2024"`, que exige un toolchain más nuevo
> que el `rust-version = "1.80"` del workspace (`Cargo.toml:27`). El piso efectivo es el
> toolchain `stable` que instala CI, no 1.80.

## Flujo de la primera puesta en marcha

```mermaid
flowchart TD
  clone[Clonar el repositorio] --> libs[Instalar bibliotecas de sistema Linux]
  libs --> install["just install<br/>pnpm install"]
  install --> codegen["just codegen<br/>pnpm codegen (Panda)"]
  codegen --> hooks["just hooks<br/>core.hooksPath = .githooks"]
  hooks --> choice{Que quieres abrir}
  choice -->|navegador| dev["just dev<br/>Vite en 127.0.0.1:1420"]
  choice -->|ventana Tauri| tauri["just tauri-dev<br/>codegen + pnpm tauri dev"]
  dev --> verify["just check<br/>gate completo"]
  tauri --> verify
```

## Pasos

1. **Instalar dependencias de la interfaz.** `just install` (`justfile:27-28`) ejecuta
   `pnpm install`. El resultado es `node_modules/`.

2. **Generar el design system.** `just codegen` (`justfile:31-32`) ejecuta `pnpm codegen`
   (`package.json:11`, `panda codegen`). Es obligatorio antes de compilar o probar la interfaz:
   `styled-system/` está en `.gitignore:13` y los componentes lo importan
   (`src/lib/components/atoms/IconButton.svelte:2-3`). CI lo corre como preparación, no como gate
   (`.github/workflows/ci.yml:218-221`).

3. **Instalar los hooks de git.** `just hooks` (`justfile:124-127`) fija
   `git config --local core.hooksPath .githooks`; los hooks viven en `.githooks/pre-commit` y
   `.githooks/pre-push` y corren lint y docs sobre lo que se va a commitear. La receta inversa es
   `just hooks-off` (`justfile:129-131`).

4. **Abrir la interfaz en el navegador.** `just dev` (`justfile:34-35`) ejecuta `pnpm dev`
   (`package.json:7`, `vite dev`). Vite sirve en `127.0.0.1:1420` con `strictPort: true`
   (`vite.config.js:17-21`): si el puerto está ocupado, falla en vez de elegir otro.

5. **Abrir la ventana de escritorio.** `just tauri-dev` (`justfile:41-43`) ejecuta `pnpm codegen`
   y después `pnpm tauri dev`; `just run` es su alias (`justfile:45-46`). Tauri arranca su propio
   `beforeDevCommand` (`pnpm dev`, `src-tauri/tauri.conf.json:7`) contra `devUrl`
   `http://localhost:1420` (`src-tauri/tauri.conf.json:8`).

Forma abreviada de los pasos 1-4, en orden y copiable:

```bash
just install
just codegen
just hooks
just dev
```

## Comprobar que funciona

- **Navegador:** `http://127.0.0.1:1420` carga el workbench Svelte; `/tool-library` abre la ventana de
  la librería de herramientas (`src/routes/tool-library/+page.svelte:6-9`).
- **Escritorio:** `just tauri-dev` abre una ventana titulada `camcraft` de 800x600
  (`src-tauri/tauri.conf.json:13-18`) en el workbench, sin documento abierto: `/` monta
  `src/routes/workbench/+page.svelte` (`src/routes/+page.svelte:2-8`) sobre el documento vacío con el
  que arranca el host (`src-tauri/src/lib.rs:2268-2269`). La pantalla de inicio ya no existe.
- **Gate completo:** `just check` (`justfile:11-12`) ejecuta `./scripts/check.sh`, que corre en
  orden: `scripts/check.sh:6-7` (gate de worktree), `:9-10` (`check-docs.sh`) y `:12-14` (el gate de
  citas: resuelve cada `path:line` y exige que la línea nombrada lleve el símbolo), después
  `scripts/check.sh:16-17` (GAPS), `:19-20` (deudas) y `:22-23` (records), `:25-32` (el arnés de tooling),
  `scripts/check.sh:34-39` (`pnpm lint`), `:41-46` (`pnpm check`) y `:48-53` (`cargo check --workspace`),
  `scripts/check.sh:55-60` (`cargo test --workspace`), `:62-74` (`pnpm test`), `:76-79` (la medición del
  corpus: `scripts/parity/run.sh`) y `scripts/check.sh:81-91` (el baseline de FlatCAM:
  `scripts/baseline/run.sh` sólo si `FLATCAM_PYTHON` está definido y es ejecutable; si no, imprime un
  `skip` que nombra la variable).
  Termina imprimiendo `all gates green` (`scripts/check.sh:93`).

Recetas sueltas del mismo gate, para correr una sola cosa:

| Receta | Qué ejecuta | Fuente |
|---|---|---|
| `just check-rust` | `cargo check --workspace` | `justfile:77-78` |
| `just test-rust` | `cargo test --manifest-path src-tauri/Cargo.toml` | `justfile:80-81` |
| `just test-rust-workspace` | `cargo test --workspace` | `justfile:83-84` |
| `just check-ui` | `pnpm check` (`svelte-kit sync && svelte-check`) | `justfile:70-71`, `package.json:16` |
| `just lint` / `just fmt-check` | `pnpm lint` (`biome check .`) | `justfile:61-62`, `justfile:67-68`, `package.json:14` |
| `just test` | `pnpm test` (`vitest run`) | `justfile:73-74`, `package.json:18` |

La receta `test-rust-workspace` todavía pasa `--exclude cam-ui --exclude cam-desktop` (`justfile:84`):
las dos crates se retiraron en `d7568dc` y `cargo` avisa que no están en el workspace. La deuda está en
`odd/debts.md` (`DEBT-005`) porque el `justfile` lo toca otra unidad; hasta entonces, el comando que esta
receta quiere ejecutar es el de la tabla.

La primera compilación del workspace es la parte lenta: el perfil `test` compila todo con
`opt-level = 2` a propósito (`Cargo.toml:60-64`), lo que cuesta una recompilación inicial del grafo.
El repositorio no mide ni declara el tiempo total de la puesta en marcha.

## Problemas frecuentes

Solo fallos cuya causa está en el repositorio.

| Síntoma | Causa | Arreglo |
|---|---|---|
| `pnpm test` o `pnpm dev` falla resolviendo `styled-system/*` | no se corrió el codegen; `styled-system/` está ignorado por git (`.gitignore:13`) | `just codegen` (`.github/workflows/ci.yml:218-221` documenta el mismo paso) |
| `pnpm check` falla con tipos de rutas de SvelteKit (`$app/...`, `$lib/...`) | falta `.svelte-kit/` (`.gitignore:4`); lo genera `svelte-kit sync` | `pnpm check` ya lo corre antes de `svelte-check` (`package.json:16`); si se llamó a `svelte-check` a mano, correr `pnpm check` |
| `just dev` sale con error de puerto en uso | `strictPort: true` en `vite.config.js:19` | liberar el 1420; `scripts/free-port.sh 1420` lo hace para un Vite anterior (`scripts/ds-dev.sh:11-12`) |
| `just tauri-dev` falla al compilar `webkit2gtk` / `gtk` / `libsoup` | faltan las bibliotecas de sistema | instalar la lista de `.github/workflows/ci.yml:273-282` |
| Los commits no disparan lint ni el chequeo de docs | nunca se corrió `just hooks`, así que `core.hooksPath` no apunta a `.githooks` | `just hooks` (`justfile:124-127`) |
| `cargo test` tarda mucho más de lo esperado la primera vez | el perfil `test` compila con `opt-level = 2` (`Cargo.toml:60-64`) | es esperado; la segunda corrida reusa `target/` |

## Preguntas abiertas

- Versión mínima de `just` que el proyecto espera: `TBD (owner: TBD)`. Ninguna receta usa
  características versionadas y el repositorio no la declara.
- Piso real de Rust: `rust-version = "1.80"` en `Cargo.toml:27` contra `edition = "2024"` en
  `src-tauri/Cargo.toml:6`. `TBD (owner: TBD)`.
- Requisitos de Windows y macOS: `TBD (owner: TBD)`. El repositorio solo enumera los de Linux, en CI.
