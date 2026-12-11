---
title: Distribución y rollback
owner: TBD
sources:
  - src-tauri/tauri.conf.json
  - src-tauri/Cargo.toml
  - Cargo.toml
  - package.json
  - justfile
  - .github/workflows/ci.yml
  - src-tauri/src/lib.rs
verified: 0c19419
status: current
---

# Distribuir el build y volver atrás

Camcraft es una aplicación de escritorio que se instala en la máquina de la persona. **No hay
servidor, no hay entorno alojado y no hay nada que desplegar en remoto**: lo que se produce es un
paquete instalable y lo que se reemplaza es el paquete instalado en esa máquina. CI no construye ni
publica paquetes: `.github/workflows/ci.yml` corre el gate (`gate`, `frontend`, `rust-a`, `rust-b`,
`policy`) y los jobs a pedido `parity`, `bench` y `perf`; ninguno ejecuta `tauri build`
(`grep "tauri build" .github/workflows/ci.yml` no devuelve nada).

## Producir el paquete

1. **Compilar la interfaz y el binario.** `just tauri-build` (`justfile:51-52`) ejecuta
   `pnpm tauri build` (`package.json:20`). La compilación equivalente desde `package.json` es
   `pnpm tauri build`.

2. **Lo que Tauri hace antes de empaquetar.** Corre `beforeBuildCommand`, que es `pnpm build`
   (`src-tauri/tauri.conf.json:9`), es decir `vite build` (`package.json:9`), y toma como frontend el
   directorio `../build` (`src-tauri/tauri.conf.json:10`; ese `build/` es salida de Vite y está en
   `.gitignore:3`, no se versiona).

3. **Qué se empaqueta.** `bundle.active = true` y `bundle.targets = "all"`
   (`src-tauri/tauri.conf.json:24-26`): todos los formatos que la plataforma anfitriona sepa producir
   (en Linux los que tenga instalados, en macOS `.app`/`.dmg`, en Windows `.msi`/`.exe`), con los
   iconos listados en `:27-33`. El identificador del paquete es `me.jvegaf.camcraft`
   (`src-tauri/tauri.conf.json:5`) y el nombre de producto `camcraft` (`:3`).

4. **Dónde queda el resultado.** Es el directorio de salida estándar de Cargo para el workspace: la
   raíz del repositorio es el workspace (`Cargo.toml:1-22`) y `/target/` está en `.gitignore:16`, así
   que los paquetes aparecen bajo `target/release/bundle/`.

> Inferred: el repositorio no nombra la ruta de los artefactos; lo anterior se deduce del layout del
> workspace y de que Cargo escribe en `target/` en la raíz.

## Ajustes del perfil de release

El perfil de release vive en la raíz del workspace, porque el workspace controla los perfiles
(`Cargo.toml:61-66`):

| Ajuste | Valor | Efecto |
|---|---|---|
| `codegen-units` | `1` | menos unidades de compilación: binario más optimizado, compilación más lenta |
| `lto` | `true` | link-time optimization sobre todo el grafo |
| `opt-level` | `3` | optimización máxima |
| `panic` | `"abort"` | sin unwinding: binario más chico; un pánico termina el proceso |
| `strip` | `true` | sin símbolos de depuración en el binario |

Un `panic = "abort"` implica que el build de release no puede capturar un pánico para mostrar un
diálogo: el proceso termina. No hay `[profile.release]` en `src-tauri/Cargo.toml`; el comentario de
`Cargo.toml:60` dice que se movió a la raíz justamente porque el workspace manda.

## Origen de la versión

La versión aparece en tres lugares y ninguno se deriva del otro:

| Archivo | Valor | Fuente |
|---|---|---|
| `src-tauri/tauri.conf.json` | `0.1.0` | `:4` |
| `src-tauri/Cargo.toml` | `0.1.0` | `:3` |
| `Cargo.toml` (`[workspace.package]`) | `0.0.1` | `:25` |

El bundle toma la versión de la configuración de Tauri; el workspace declara otra. Subir la versión
es, hoy, editar a mano cada lugar que deba coincidir.

> Inferred: Tauri resuelve `version` de `tauri.conf.json` cuando el campo está presente, que es el
> caso (`:4`). El repositorio no documenta cuál manda.

## Verificar el paquete

No hay health check ni smoke test automatizado del paquete: la ventana "se verifica compilándola, no
por automatización", y el comportamiento que expone se prueba sin pantalla en `cam-app`, `cam-view` y
`cam-ui` (`src-tauri/crates/cam-desktop/src/main.rs:6-8`). La comprobación honesta es abrir el paquete
instalado y confirmar que la ventana arranca en el workbench, sin documento abierto —la pantalla de
inicio ya no existe— y que la app puede abrir un `.cmc` (`/` monta `src/routes/workbench/+page.svelte`,
`src/routes/+page.svelte:2-8`; el estado inicial del host es un documento nuevo vacío,
`src-tauri/src/lib.rs:2141-2147`).

## Volver atrás

"No hay rollback" en el sentido de servidor: no hay despliegue que revertir, ni migración de base de
datos, ni tráfico que desviar. Volver atrás es reemplazar el paquete instalado por uno anterior.

1. **Reinstalar el paquete anterior.** Guardar cada paquete producido por `pnpm tauri build` antes de
   reemplazarlo. Volver atrás es instalar ese artefacto sobre el actual; el sistema operativo
   reemplaza los binarios de la aplicación.

2. **Reconstruir desde el commit anterior.** Si no hay artefacto guardado, `git` sobre el commit
   anterior y `pnpm tauri build` produce un paquete equivalente al que se publicó entonces. Nada del
   proceso depende de un estado remoto.

3. **Los datos del usuario no vuelven atrás con el binario.** `recents.json`
   (`src-tauri/src/lib.rs:48-49`) y `settings.json` (`:120-121`) viven bajo `app_data_dir()/camcraft`
   (`:2249`) y `tools.sqlite` en el mismo directorio (`:1315`, `:1368`). Reinstalar una versión anterior
   no los toca. El host nunca siembra la librería: la crea vacía en la primera escritura
   (`ToolLibrary::open`, `src-tauri/src/lib.rs:1686`), así que un downgrade sobre una biblioteca
   existente la deja como está. El shell egui heredado sí la siembra, y sólo cuando el archivo no
   existe (`cam-ui/src/tool_library/library.rs:98-106`).

4. **Los documentos sí pueden volverse ilegibles.** Un `.cmc` guardado por un build más nuevo lleva la
   etiqueta `camcraft/document@1` (`cam-model/src/lib.rs:27`) y un build que no la soporte lo rechaza
   con `ModelError::UnsupportedSchema` en vez de abrirlo a medias (`cam-model/src/lib.rs:1341-1348`).
   Antes de bajar de versión hay que saber si el esquema cambió: si cambió, los documentos guardados
   con el build nuevo no abren con el viejo, y no hay conversión hacia atrás en el repositorio.

5. **Los documentos no se pierden por partes.** El contenedor preserva byte a byte las entradas del ZIP
   que el build no interpreta (`cam-store/src/document.rs:15-25`), así que abrir y guardar con un build
   anterior no borra datos que el build nuevo hubiera escrito en entradas extra —solo falla antes, en
   la validación del esquema, si la etiqueta no coincide.

## Preguntas abiertas

- Canal de release (estable/beta, numeración, cadencia): `TBD (owner: TBD)`. El repositorio no
  configura ninguno.
- Firma de código y notarización: `TBD (owner: TBD)`. `src-tauri/tauri.conf.json` no declara claves ni
  identidad de firma.
- Feed de actualizaciones y auto-update: `TBD (owner: TBD)`. No hay plugin `updater` en
  `src-tauri/tauri.conf.json` ni en las dependencias de `src-tauri/Cargo.toml`.
- Dónde se alojan los artefactos y quién los publica: `TBD (owner: TBD)`. CI no publica nada.
- Cuál es la fuente única de la versión: `TBD (owner: TBD)`. Hoy hay tres valores, dos distintos.
- Cómo se conserva el paquete anterior para el rollback (dónde, por cuánto tiempo): `TBD (owner: TBD)`.
