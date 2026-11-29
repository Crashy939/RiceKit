# Arquitectura de RiceKit 0.1.0

## Principio rector

La CLI es una capa de presentación. Toda decisión (validar, planificar,
respaldar, aplicar, recargar, verificar, restaurar y registrar estado) vive en
la biblioteca `ricekit`. Una futura interfaz gráfica podrá llamar a las mismas
funciones sin reimplementar el motor.

## Mapa de módulos

```
src/
├── main.rs          bin `ricectl`: parsea argumentos e imprime resultados
├── cli.rs           definición de comandos con clap
├── lib.rs           puntos de entrada públicos de la biblioteca
├── error.rs         RiceKitError + alias Result
├── manifest/
│   ├── schema.rs    structs serde de rice.toml
│   ├── parser.rs    lectura y canonicalización del rice
│   └── validator.rs validación, compatibilidad y dependencias
├── core/
│   ├── apply.rs     planificación, staging, aplicación, verificación, lock
│   ├── backup.rs    creación, listado y restauración de respaldos
│   ├── rollback.rs  restauración del último respaldo
│   └── state.rs     state.toml, transacciones
├── system/
│   ├── packages.rs  detección con `pacman -Q`
│   ├── filesystem.rs rutas XDG, escritura atómica, seguridad de rutas
│   └── process.rs   ejecución directa de comandos, señales, detección de root
└── adapters/
    ├── mod.rs       trait Adapter + registro
    └── *.rs         un adaptador por aplicación soportada
```

## Flujo de aplicación

```
CLI            -> parseo de argumentos
parser         -> carga de rice.toml
validator      -> esquema, metadatos, rutas, archivos, ejecución automática
validator      -> compatibilidad (distribución / compositor)
packages       -> dependencias obligatorias y opcionales
apply::build_plan -> expansión de dotfiles a operaciones por archivo
CLI            -> mensaje de confirmación (omitido en --dry-run)
backup         -> copia de los archivos existentes + lista de archivos gestionados
apply          -> staging en $XDG_CACHE_HOME/ricekit/temporary
apply          -> escritura atómica en $XDG_CONFIG_HOME
adapters       -> recarga best-effort de los componentes instalados
apply          -> verificación byte a byte
state          -> actualización de state.toml solo tras el éxito
```

Si falla cualquier paso posterior al respaldo, `fail_operation` restaura el
respaldo, registra la transacción como `rolled_back` y, si la restauración
también falla, informa de la ruta exacta del respaldo para recuperarlo a mano.

## Respaldos y rollback

Cada backup contiene:

- `metadata.toml` con `planned` (todos los archivos que iban a escribirse) y
  `files` (los que existían antes).
- `dotfiles/` con el contenido original de `files`.

El rollback elimina `planned - files` (archivos creados por el rice) y copia
de vuelta `files` (archivos preexistentes). También poda los directorios que
quedaron vacíos. Así, cambiar de rice y volver atrás no deja residuos ni
sobrescribe archivos no gestionados.

## Estado y transacciones

`state.toml` guarda el rice activo, el último respaldo, los componentes y la
lista de archivos gestionados. Solo se escribe cuando la operación termina
correctamente. Cada operación deja un registro en
`$XDG_STATE_HOME/ricekit/transactions/`, y los eventos `tracing` se envían a
`$XDG_STATE_HOME/ricekit/logs/ricekit.log`.

## Seguridad

1. `ricectl` se niega a ejecutarse como root.
2. Ningún comando pasa por una shell: se usa `Command::new(program).args(...)`.
3. El manifiesto no puede ejecutar scripts; los adaptadores solo ejecutan
   comandos fijos definidos en el código.
4. Las rutas se validan antes de crear o borrar cualquier archivo.
5. Los destinos se escriben con `NamedTempFile` + `rename` atómico.
6. Un archivo de bloqueo con PID evita dos aplicaciones simultáneas; los
   bloqueos huérfanos se detectan consultando `/proc/<pid>`.
7. `--dry-run` y la confirmación interactiva limitan cambios accidentales.

## Extensibilidad

Para añadir una aplicación:

1. Crear `src/adapters/<app>.rs` implementando `Adapter`.
2. Registrarla en `adapters::all()`.
3. Añadir su nombre a `SUPPORTED_COMPONENTS`.

El formato del manifiesto ya admite claves adicionales en `[components]`,
por lo que no hace falta cambiar el esquema.

## Extensions de v0.1.1

### Bloqueo exclusivo (FIX-001)

`system/locking.rs` mantiene dos `flock(2)` exclusivos: uno sobre
`$XDG_STATE_HOME/ricekit/ricekit.lock` y otro sobre
`$XDG_CONFIG_HOME/ricekit/ricekit.lock`. Se adquieren siempre en ese orden
(estado y después configuración) para evitar interbloqueos. El segundo lock
cierra el caso en que dos procesos con distinto estado intentaran modificar
el mismo árbol de configuración. Los archivos **nunca se eliminan ni se
sustituyen**: el bloqueo pertenece al descriptor de archivo, por lo que el
sistema lo libera automáticamente cuando el proceso termina, incluso con
SIGKILL. La política es *fail-fast*.

### Transacciones (FIX-002)

`core/transaction.rs` persiste cada operación antes de modificar archivos.
Transiciones válidas:

```
PREPARING -> BACKING_UP -> BACKUP_COMPLETE -> APPLYING_FILES ->
ACTIVATING_COMPONENTS -> VERIFYING -> COMMITTING -> COMMITTED

Cualquier fase intermedia -> ROLLING_BACK -> ROLLED_BACK
Cualquier fase intermedia -> ABORTED (cuando no hubo escrituras)
Cualquier fase intermedia -> RECOVERY_REQUIRED (al detectar interrupción)
```

Cada fase se escribe con `NamedTempFile` + `rename` + `fsync` del archivo y
del directorio. Los IDs contienen timestamp, PID, nanosegundos y un contador
atómico para evitar colisiones.

### Planificador e inventario (FIX-004/005/006)

`core/planner.rs` produce una lista tipada de operaciones
(`CREATE_FILE`, `UPDATE_FILE`, `REMOVE_MANAGED_FILE`, `BACKUP_FILE`, etc.) a
partir del estado confirmado, el inventario y el rice objetivo. Esa misma
lista se muestra en `--dry-run` y se ejecuta en `apply`. `core/inventory.rs`
guarda en `inventory.toml` el propietario, la transacción, el hash aplicado y
la política de restauración de cada archivo gestionado.

### Recuperación (FIX-002/010)

`core/recovery.rs` detecta transacciones en fases no terminales y aplica
acciones compensatorias. Es idempotente: repetir `ricectl recover` no produce
cambios adicionales. Mientras exista una transacción pendiente, las operaciones
de escritura se rechazan con un mensaje que indica `ricectl recover`.

### Metadatos (FIX-003)

`system/metadata.rs` registra modo, propietario, tamaño, mtime y hash SHA-256
en `file-metadata.toml` dentro de cada backup. Los backups antiguos sin este
sidecar siguen siendo restaurables en contenido, pero se advierte que no se
pueden restaurar permisos originales.

## Módulo remoto (v0.3.0)

```
CLI (src/main.rs)
    |
    v
remote/  -> repository / trust / sync / transport / catalog
            resolver / download / archive / provenance / updates / cache
    |
    v  (directorio de preparación ya validado)
library/ -> importación e inventario local
    |
    v
core/  -> transacciones, locking, respaldos y apply
```

`remote` no modifica el escritorio. Solo entrega a `library` un directorio
validado. Las operaciones de red se hacen sin mantener bloqueos del motor;
estos se adquieren únicamente para publicar catálogos, importar y registrar
procedencia. El orden global de bloqueos es biblioteca -> estado ->
configuración.

La biblioteca local sigue siendo la única fuente de verdad para los paquetes
instalados. El rice activo se lee de `state.toml`.

## Gestor de dependencias (v0.4.0)

```
CLI (deps, apply --install-deps)
        |
        v
dependencies/
    policy -> resolver -> planner -> transaction -> backend -> verifier
                                                        |
                                                   backends/pacman
        |
        v
library/ (inventario informativo de uso de paquetes)
```

`dependencies` es una capa de coordinación: Pacman sigue siendo la fuente de
verdad del estado del sistema. El backend simulado solo existe en debug y no
puede sustituir al backend privilegiado en release. La elevación se limita a
`/usr/bin/sudo /usr/bin/pacman -S --needed -- ...`, con confirmación previa.

