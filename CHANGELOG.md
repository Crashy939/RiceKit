# Changelog

## [0.4.0] — 2026-11-29 — Dependency Manager

Gestión declarativa de dependencias sin reemplazar a Pacman.

### Preparación

- Rama `develop/v0.4.0` desde el tag `v0.3.0` (commit `124720a`).
- Ejecutadas las 104 pruebas de la versión anterior.
- Privilegios, TLS real, ENOSPC y cargo audit permanecen SKIPPED y documentados.

### Añadido

- Módulo `src/dependencies/` con backend Pacman, backend simulado de pruebas
  (solo debug), política de nombres, resolución, planificación, verificación,
  inventario, transacciones y recuperación.
- Comandos `deps check/info/list/plan/install/unused/history/recover` y
  `apply --install-deps` con dry-run combinado.
- Salida JSON para consultas de dependencias.
- Integración de `doctor` con Pacman, elevación y operaciones pendientes.
- Documentación: `dependency-manager.md`, `package-manager-backends.md`,
  `privilege-model.md` y `dependency-security.md`.

### Seguridad

- Instalación privilegiada deshabilitada por defecto; se requiere configuración
  explícita y confirmación del usuario.
- Sin `-Sy`, sin `--noconfirm`, sin shell, sin `-E`, sin sudoers, sin
  desinstalación y sin manipulación de `db.lck`.
- Nombres de paquetes validados estrictamente; catálogos remotos no pueden
  controlar opciones ni rutas de Pacman.

### Pruebas

- Conservadas las pruebas anteriores; añadidas pruebas unitarias de policy,
  inventario y transacciones, más escenarios con backend simulado.
- Estrategia de escala con 5 a 1000 dependencias sintéticas.
- Binario release 5,33 MB; arranque 1,68 ms; resolución local típica <100 ms.

### Limitaciones

- No se ejecutaron instalaciones reales con Pacman por falta de entorno
  desechable autorizado.
- No se declara apta para instalación automática general.

## [0.3.0] — 2026-11-29 — Remote Repositories

Repositorios remotos descentralizados sobre la biblioteca local de v0.2.0.

### Preparación

- Inicializado repositorio Git; commit base de v0.2.0 `53f5316` y tag `v0.2.0`.
- Rama de desarrollo `develop/v0.3.0`.
- Cerradas verificaciones locales pendientes: random + apply real,
  recuperación de eliminación y reparación interrumpidas, concurrencia
  combinada y biblioteca compartida desde distinto XDG_STATE_HOME.
- `verify --all` optimizado: de ~12,6 s a ~102 ms con 1000 rices.

### Añadido

- Módulo `src/remote/` con repositorios, catálogos, transporte HTTPS,
  confianza, firmas Ed25519, sincronización, caché, resolución, descarga,
  extracción segura, procedencia, actualizaciones y publicación básica.
- Comandos `repo`, `trust`, `download`, `updates`, `update`, `cache`, `pack`
  y `repo build`; búsqueda e info remota y salida JSON.
- Catálogo `index.toml` con secuencia, expiración, hashes y tamaños.
- Id de paquete remoto `repo/id@version` con registro de procedencia.
- `docs/repository-spec.md`, `docs/package-format.md`,
  `docs/trust-model.md` y `docs/remote-security.md`.
- `examples/remote-repository/` con catálogo firmado por una clave de prueba
  (la clave privada NO se incluye).

### Seguridad

- HTTPS obligatorio; TLS sin desactivación; máximo 3 redirecciones;
  streaming con hash; límites de catálogo, archivo y descompresión.
- Sin confianza automática: la clave se autoriza explícitamente y queda
  asociada a un repositorio.
- Protección contra catálogos antiguos, expirados, modificados y con firma
  inválida.
- Extracción tar.zst con validación por entrada; sin enlaces ni archivos
  especiales.

### Dependencias

- `ureq`, `ed25519-dalek`, `tar`, `zstd`, `semver` y `url`, justificadas en
  Cargo.toml. Binario release: 5,08 MB (objetivo < 8 MB).

### Estado

- Las verificaciones críticas heredadas de v0.1.2/v0.2.0 siguen pendientes y
  documentadas en docs/technical-debt.md.
- No se declara apto para producción.

## [0.2.0] — 2026-11-29 — Local Library

Nueva biblioteca local de rices sobre el motor verificado de v0.1.2.

### Añadido

- Módulo `src/library/` con almacenamiento, registro, importación,
  eliminación, consultas, integridad, versionado, selección, metadatos y
  reparación.
- Comandos: `import`, `list`, `search`, `verify`, `remove`, `favorite`,
  `unfavorite`, `export`, `random` y `library check/repair`.
- `info` y `apply` aceptan rutas locales, IDs e `ID@versión`.
- Salida JSON determinista y versionada en comandos de consulta.
- Etiquetas `[rice].tags` compatibles con manifiestos antiguos.
- Bloqueo de biblioteca con orden global biblioteca -> estado -> configuración.
- Límites de importación: 1 MiB de manifiesto, 20000 archivos, 1 GiB y
  profundidad 32. Se rechazan symlinks, hardlinks y archivos especiales.
- `docs/library-spec.md` y `docs/technical-debt.md`.

### Corregido

- El rice activo se obtiene únicamente de `state.toml`, sin duplicar la
  fuente de verdad en `library.toml`.
- La eliminación de un rice con una sola versión ya no exige indicar la
  versión explícitamente.
- Los favoritos pertenecen al ID y afectan a todas sus versiones.
- `library.toml` se escribe de forma atómica y duradera.

### Pruebas

- Conservadas las 75 pruebas de v0.1.2.
- Añadidas 17 pruebas de biblioteca y salida JSON.
- Total: 92 pruebas automatizadas.
- Escenarios reproducibles en validation/v0.2.0/: importación, duplicados,
  conflictos, versiones, búsqueda, verificación, eliminación, exportación,
  100 ciclos de concurrencia con 4 procesos y una importación interrumpida
  con SIGKILL recuperada mediante `ricectl recover`.
- Pruebas de escala con 1, 10, 100 y 1000 rices y 100 ciclos de
  importación/eliminación.

### Limitaciones

- Las verificaciones críticas pendientes de v0.1.2 siguen registradas en
  docs/technical-debt.md y no se consideran aprobadas.
- `random` y la reparación completa se verificaron en modo plan/entorno
  aislado; el ciclo real de componentes sigue pendiente de escritorio de
  pruebas.

## [0.1.2] — 2026-11-28 — Core Verification

Versión de verificación del motor de v0.1.1. Sin nuevas funcionalidades de
versiones posteriores.

### Añadido

- Instrumentación de pruebas en `system/test_hooks.rs`, compilada solo en
  builds de depuración. Permite pausar fases concretas de una transacción
  mediante variables de entorno; el binario release no contiene los hooks y
  un manifiesto no puede activarlos.
- Bloqueo exclusivo adicional sobre `$XDG_CONFIG_HOME/ricekit/ricekit.lock`.
  El lock se adquiere siempre en orden estado -> configuración para evitar
  interbloqueos. Esto cierra el caso en que dos procesos con distinto
  `XDG_STATE_HOME` modificaban el mismo `XDG_CONFIG_HOME`.
- Reverificación de rutas simbólicas y hashes de origen inmediatamente antes
  de escribir (TOCTOU).
- Detección explícita del formato de configuración de Hyprland: Hyprlang frente
  a Lua. Lua no se valida con el validador de Hyprlang y nunca se ejecuta.
- Verificación posterior a la recarga mediante `hyprctl configerrors`, además
  de `hyprctl reload` y `hyprctl version`.
- Consulta única de `pacman -Q` en `doctor` (OPT-001).

### Corregido

- Colisión del lock entre instancias con distinto estado pero igual
  directorio de configuración (VERIFY-006).
- El comando `doctor` pasó de ~247 ms a ~40 ms.
- Rendimiento de applies grandes: el tamaño del lote de persistencia de
  progreso se ajustó de 50 a 500 operaciones; la recuperación sigue siendo
  determinista porque el plan y el respaldo son duraderos antes de escribir.

### Pruebas

- Conservadas las 59 pruebas anteriores.
- Añadidas 16 pruebas de verificación: interrupciones reales con SIGINT,
  SIGTERM y SIGKILL en siete fases, recuperación dentro de lotes en doce
  puntos, consistencia del commit, seguridad de sistema de archivos con
  sustitución de symlinks y directorios, migración desde v0.1.0 y ciclo de
  vida sintético de procesos gestionados.
- Total: 75 pruebas automatizadas.
- 50 ciclos de cambio de rice y 100 ciclos de concurrencia con ocho procesos.

### Limitaciones pendientes

- Sin sesión gráfica desechable: no se probó la aplicación real de rices en
  Hyprland ni la recuperación de configuraciones inválidas en el compositor.
- Sin elevación a root, sin red aislada, sin agotamiento de disco real y sin
  `cargo audit`. Estas pruebas se reportan como SKIPPED.

## [0.1.1] — 2026-11-28 — Core Stabilization

Versión correctiva de v0.1.0. No añade funcionalidades de versiones posteriores.

### Corregido

- **FIX-001 (P0) — Concurrencia.** Sustituido el lock basado en existencia de archivo por `flock(2)` mediante `fs2`. El lock se adquiere antes de leer el estado, se mantiene durante toda la transacción y se libera automáticamente incluso con SIGKILL. Los IDs de backup y transacción incluyen PID, nanosegundos y un contador atómico; la creación de directorios de backup usa `create_new`-equivalente y rechaza colisiones. Alcance documentado: un lock por `XDG_STATE_HOME/ricekit` que cubre estado, inventario, transacciones, respaldos y todos los archivos gestionados.
- **FIX-002 (P0) — Transacciones.** Nuevo módulo `core/transaction.rs` con fases persistentes (`PREPARING` … `ABORTED`), escritura atómica y duradura (fsync de archivo y directorio), migración de registros v0.1 y detección de transacciones incompletas. `ricectl recover` aplica compensaciones idempotentes.
- **FIX-003 (P0) — Metadatos.** Nuevo `system/metadata.rs`: se registran modo Unix, UID/GID, tamaño, mtime y hash SHA-256 en un sidecar por backup; apply conserva permisos de archivos existentes y usa `0600` para archivos nuevos; rollback restaura permisos y mtime. No se restauran propietarios ni bits especiales (documentado).
- **FIX-004 (P1) — Inventario.** Nuevo `core/inventory.rs` con propietario, transacción, existencia previa, hash aplicado, política de restauración y detección de modificaciones manuales.
- **FIX-005 (P1) — Planificador.** Nuevo `core/planner.rs`: un único plan tipado es usado por `apply`, `--dry-run` y rollback; el plan se vuelve a comprobar antes de ejecutar y las operaciones destructivas no contempladas se rechazan.
- **FIX-006 (P2) — Dry-run detallado.** La salida muestra `[CREATE]`, `[UPDATE]`, `[REMOVE]`, `[RESTORE]`, componentes, dependencias, conflictos y resumen.
- **FIX-007 (P1) — Ciclo de vida.** Nuevo `core/reconciliation.rs`. Solo se detienen servicios persistentes gestionados por RiceKit (PID verificado); Rofi, Kitty y el compositor nunca se finalizan.
- **FIX-008 (P1) — Adaptadores.** Ampliada la interfaz con `kind`, `capabilities`, `runtime_status`, `validate_config`, `start`, `stop` y `reload`; las operaciones no soportadas devuelven `Unsupported` en lugar de simular éxito.
- **FIX-009 (P1) — Hyprland.** Validación básica de sintaxis (llaves, `source=`, `exec`), detección de sesión y verificación de recarga con `hyprctl version`, sin finalizar el compositor ni iniciar una segunda sesión.
- **FIX-010 (P0/P1) — Rollback completo.** Restaura archivos, permisos, inventario, rice activo y componentes; crea un backup de seguridad de la operación de rollback; distingue resultado parcial cuando no puede restablecerse el estado operativo.

### Nuevos comandos

- `ricectl recover` y `ricectl recover --dry-run`
- `ricectl transactions` y `ricectl transactions --id <id>`
- `ricectl status --verbose`
- `ricectl rollback --dry-run`

### Migración

- `state.toml` pasa a schema 2; se conserva una copia `state-v1-*.toml` antes de migrar.
- Los registros de transacción v0.1 se migran automáticamente al leerlos.
- Los backups v0.1 siguen siendo legibles; carecen de sidecar de metadatos y se advierte que no pueden restaurar permisos originales.

### Dependencias

- `fs2`: justificada por el requisito de `flock(2)` sin FFI propio.
- `sha2`: justificada por el hash SHA-256 de integridad y detección de cambios manuales.

### Pruebas

- Conservadas las 32 pruebas de v0.1.0 (una aserción ajustada al nuevo backup de seguridad del rollback).
- Añadidas 8 pruebas de regresión `tests/v011_regression.rs` y 17 pruebas unitarias nuevas.
