---
title: Camcraft — documentación
owner: TBD
sources: []
verified: 0c19419
status: current
---

# Camcraft — documentación

Camcraft es una aplicación de escritorio de CAM para PCB: recibe los archivos de una placa (Gerber
RS-274X, taladrado Excellon, DXF, SVG), deja editarlos y emitir el G-code que la mecaniza
(`docs/architecture/c4-context.md`). Está construida como Tauri 2 —un host Rust en `src-tauri/` y una
SPA SvelteKit con Vite en `src/`— sobre un workspace de crates Rust que va de la geometría al
post-proceso (`package.json`, `Cargo.toml`, `src-tauri/tauri.conf.json`).

## Empezar aquí

De un clon limpio a la ventana abierta, en tres comandos:

```bash
just install    # pnpm install (justfile:27-28)
just codegen    # pnpm codegen, el design system de Panda (justfile:31-32)
just tauri-dev  # codegen + pnpm tauri dev (justfile:41-43)
```

Los requisitos previos, las bibliotecas de sistema de Linux, la suite de verificación y los problemas
frecuentes están en **[Puesta en marcha local](operations/local-setup.md)**. Lo que el repositorio no
declara se dice ahí como no declarado.

Atajos: [Glosario](glossary.md) · [Contexto de sistema](architecture/c4-context.md) →
[Contenedores](architecture/c4-containers.md) · [Índice de ADRs](adr/README.md).

## Arquitectura

| Documento | Qué responde |
|---|---|
| [Contexto de sistema (C4 nivel 1)](architecture/c4-context.md) | Quién usa la aplicación y qué sistemas externos toca: los archivos de fabricación que entran y el G-code que sale. |
| [Contenedores (C4 nivel 2)](architecture/c4-containers.md) | Qué procesos desplegables hay —host Tauri, SPA, `cam-cli`, el shell egui heredado— y qué crate hace qué. |
| [Despliegue](architecture/deployment.md) | Dónde corre cada contenedor, qué entornos existen y cómo se produce el bundle instalable. |
| [Requisitos no funcionales](architecture/nfr.md) | Los techos de regresión de performance y los presupuestos de tiempo de CI, con la medición que los produce. |

## API

| Documento | Qué responde |
|---|---|
| [Contrato de IPC de Tauri](api/tauri-ipc.md) | La forma exacta de cada `#[tauri::command]`: argumentos, DTO de respuesta y códigos de error. |
| [Referencia de la CLI](api/cli.md) | Los subcomandos de `cam-cli`, qué va a stdout y a stderr, y la tabla de códigos de salida. |

## Operaciones

| Documento | Qué responde |
|---|---|
| [Puesta en marcha local](operations/local-setup.md) | De un clon limpio a la ventana abierta y la suite en verde, con los requisitos que el repo declara. |
| [Configuración](operations/config.md) | Las variables de entorno y los archivos que la aplicación escribe en su directorio de datos. |
| [Catálogo de errores](operations/errors.md) | Qué significa cada error de las tres capas, qué ve la persona y si reintentar sirve. |
| [Distribución y rollback](operations/deploy-and-rollback.md) | Cómo se produce y se instala el bundle, y cómo se vuelve a la versión anterior. |
| [Deuda técnica por clase](operations/tech-debt.md) | Las cuatro clases de deuda, cuándo se paga cada una y el registro que las lleva. |

## Seguridad

| Documento | Qué responde |
|---|---|
| [Clasificación de datos](security/data-classification.md) | Qué datos toca la aplicación, dónde quedan escritos y quién puede leerlos. |
| [Modelo de amenaza](security/threat-model.md) | STRIDE por frontera de confianza: el webview, las rutas que llegan como cadena, los diálogos y las capabilities. |

## Decisiones

| Documento | Qué responde |
|---|---|
| [Índice de ADRs](adr/README.md) | Qué es un ADR en este repositorio, cómo se numera (`NNNN-kebab-title.md`, global) y por qué todavía no hay ninguno. |

## Capacidades (`docs/features/`)

Una carpeta por capacidad, con el README como nivel 3 de C4 y solo los archivos que tienen material.

| Capacidad | Qué responde | Documentos |
|---|---|---|
| [Importación de tablero](features/board-import/README.md) | Convierte Gerber, Excellon, DXF y SVG —y una carpeta de fabricación entera— en capas en milímetros. | [datos](features/board-import/data.md) · [flujos](features/board-import/flows.md) |
| [Autoría de toolpaths y geometría](features/cam-authoring/README.md) | Todo cambio visible del documento como comando: añadir toolpaths y mover, borrar, combinar o restar geometría. | [flujos](features/cam-authoring/flows.md) |
| [Automatización headless](features/cli-automation/README.md) | El producto entero sin ventana: el contrato que permite encadenar comandos desde un script o un job de CI. | [flujos](features/cli-automation/flows.md) |
| [Documento y espacio de trabajo](features/document-workspace/README.md) | Crear, abrir y guardar un `.cmc`, el arranque import-first (sin pantalla de inicio), la vista 2D por capa, el ciclo sucio/deshacer y los ajustes. | [datos](features/document-workspace/data.md) · [estados](features/document-workspace/states.md) · [flujos](features/document-workspace/flows.md) |
| [Exportación e intercambio](features/export-interchange/README.md) | Escribe el documento como DXF, SVG, Gerber o Excellon, y nombra lo que un formato no puede llevar. | [flujos](features/export-interchange/flows.md) |
| [Simulación y preview](features/simulation-preview/README.md) | Qué le hace un programa a la pieza: barre el `MoveStream` sobre un campo de alturas y dibuja el resultado. | [flujos](features/simulation-preview/flows.md) |
| [Biblioteca de herramientas](features/tool-library/README.md) | La base SQLite de herramientas, su ventana propia, la importación y exportación en JSON, y cómo un `Toolpath` se ata a una de ellas. | [datos](features/tool-library/data.md) · [flujos](features/tool-library/flows.md) |
| [Generación y post-proceso](features/toolpath-generation-post/README.md) | De un `Toolpath` declarativo al texto G-code, con el emisor único y el dialecto `.pp`. | [flujos](features/toolpath-generation-post/flows.md) |

El vocabulario de todas ellas —capa, entidad, toolpath, operación, avance, `.cmc`, `.pp`— está en el
**[glosario](glossary.md)**, que es su único lugar.

## Histórico y planificación

### `docs/planning/` — planificación viva

Los cinco primeros documentos de planificación se movieron aquí desde la raíz de `docs/`; siguen en uso
y sus referencias cruzadas apuntan a este árbol.

| Documento | Qué responde |
|---|---|
| [System design](planning/SYSTEM_DESIGN_CAMCRAFT.md) | El diseño de sistema del producto, la referencia que usan los otros cuatro. |
| [Análisis de gaps](planning/GAPS_CAMCRAFT.md) | La distancia entre el producto anterior que vive en este worktree y lo que exige el plan, hueco por hueco. |
| [Roadmap](planning/ROADMAP_CAMCRAFT.md) | El plan de ejecución por fases y el orden en que se cierran los huecos. |
| [Migración a Tauri 2](planning/MIGRATION_TAURI.md) | Cómo se reemplaza el shell egui por Tauri 2, fase por fase. |
| [Integración de dominio](planning/DOMAIN_INTEGRATION_TAURI.md) | Cómo se integran los crates de `src-tauri/crates` al stack Tauri. |
| [Paridad con FlatCAM](planning/flatcam-parity/README.md) | Qué puede hacer FlatCAM que Camcraft no puede invocar hoy, medido en 190 filas de capacidad y 154 comandos, y las 34 olas que cierran la distancia. |

### `docs/old/` — historia (`status: stale`)

Trece documentos de las etapas anteriores del producto. No se actualizan: se conservan como registro y
llevan `status: stale` para que el checker los marque en vez de darlos por vigentes.

| Documento | Qué guarda |
|---|---|
| [Plan de camcraft](old/Plan%20de%20camcraft.md) | El plan original del producto. |
| [Formats and contracts](old/format.md) | Los formatos y contratos de archivo de la primera etapa. |
| [Importing geometry (M3)](old/m3-import.md) | El hito de importación de geometría. |
| [Authoring and editing vectors (M2)](old/m2-authoring.md) | El hito de autoría y edición de vectores. |
| [Pocket and drilling toolpaths (M4)](old/m4-toolpaths.md) | El hito de toolpaths de bolsillo y taladro. |
| [Simulation and the 3D preview (M5)](old/m5-simulation.md) | El hito de simulación y preview 3D. |
| [Depth-variant strategies (M6)](old/m6-toolpaths.md) | El hito de las estrategias con profundidad variable. |
| [V-Carve (M7)](old/m7-vcarve.md) | El hito de tallado en V. |
| [Moulding (M8)](old/m8-moulding.md) | El hito de moldurado. |
| [Nesting (M9)](old/m9-nesting.md) | El hito de anidado. |
| [Documents & scripting (M10)](old/m10-documents.md) | El hito de documentos y scripting. |
| [Region booleans](old/region-booleans.md) | Los booleanos de región y las islas de bolsillo que los resolvieron. |
| [RUST_PORT_LOGIC.md](old/RUST_PORT_LOGIC.md) | La lógica extraída de FlatCAM Plus para el port a Rust, usada como especificación de referencia. |

## Cómo se mantiene esto

Cada documento declara en su front matter los globs de código que describe (`sources`) y el commit en
que se verificó por última vez (`verified`). Un cambio en esos archivos lo vuelve obsoleto de forma
detectable: `node <skill>/scripts/docs-check.mjs` desde la raíz del repositorio lista los documentos
afectados, los enlaces rotos y los diagramas mal formados. Un documento histórico no se reescribe: se
marca `status: stale`.

Este README es el punto de entrada y enlaza todo el árbol, y no declara `sources` porque un índice de enlaces no describe código: la obsolescencia es de los documentos a los que apunta.
