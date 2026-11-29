# RiceKit

**CLI-first, ligero y reversible:** gestor de personalizaciones de escritorio
Linux (`rices`) basado en manifiestos TOML y dotfiles.

La versión 0.4.0 añade gestión declarativa de dependencias sobre Pacman:
consulta, resolución, planes, instalación con consentimiento explícito,
verificación posterior, transacciones y recuperación. RiceKit coordina a
Pacman sin reemplazarlo; la instalación privilegiada está deshabilitada por
defecto mientras permanezcan pendientes las verificaciones críticas de
entorno.

Ver CHANGELOG.md, docs/dependency-manager.md, docs/privilege-model.md y
validation/v0.4.0/summary.md.

v0.1.1 añade bloqueo exclusivo mediante `flock`, transacciones persistentes
con recuperación, conservación de permisos y metadatos, inventario de archivos
gestionados, planificador central, dry-run detallado y reconciliación de
componentes. Ver [CHANGELOG.md](CHANGELOG.md).

## Instalación

```sh
cargo build --release
install -Dm755 target/release/ricectl ~/.local/bin/ricectl
```

No se requiere ningún servicio en segundo plano.

## Uso

```sh
ricectl --help
ricectl --version          # ricectl 0.1.0
ricectl doctor
ricectl validate ./examples/tokyo-night
ricectl info ./examples/tokyo-night
ricectl apply ./examples/tokyo-night --dry-run
ricectl apply ./examples/tokyo-night
ricectl status
ricectl status --verbose
ricectl backups
ricectl backup
ricectl rollback --dry-run
ricectl rollback
ricectl transactions
ricectl transactions --id <id>
ricectl recover --dry-run
ricectl recover

ricectl import ./examples/tokyo-night
ricectl import ./examples/tokyo-night --dry-run
ricectl list
ricectl list --favorites
ricectl search dark
ricectl info tokyo-night
ricectl apply tokyo-night
ricectl verify --all
ricectl favorite tokyo-night
ricectl export tokyo-night ./exports/
ricectl random --dry-run
ricectl library check
ricectl library repair --dry-run

ricectl repo add demo https://example.org/index.toml
ricectl trust add demo ./test-key.pub
ricectl repo sync
ricectl search tokyo --remote
ricectl download demo/tokyo-night@1.1.0
ricectl updates
ricectl cache info
ricectl pack ./tokyo-night ./tokyo-night-1.0.0.tar.zst

ricectl deps check tokyo-night
ricectl deps plan tokyo-night
ricectl deps install tokyo-night --dry-run
ricectl apply tokyo-night --install-deps --dry-run
ricectl deps history
ricectl deps recover
```

`ricectl apply` valida el manifiesto, comprueba compatibilidad y
dependencias, muestra el plan, pide confirmación, crea un respaldo, aplica los
dotfiles, recarga los componentes disponibles y verifica el resultado. Si
algo falla, restaura automáticamente el respaldo.

Se incluyen dos rices de ejemplo (`tokyo-night` y `nord-frost`) para probar
el cambio entre configuraciones.

## Estructura de datos (XDG)

```
~/.config/ricekit/config.toml
~/.local/share/ricekit/rices/
~/.local/share/ricekit/backups/
~/.local/state/ricekit/state.toml
~/.local/state/ricekit/transactions/
~/.local/state/ricekit/logs/
~/.cache/ricekit/temporary/
```

Todas las rutas respetan `XDG_CONFIG_HOME`, `XDG_DATA_HOME`,
`XDG_STATE_HOME` y `XDG_CACHE_HOME`. Los destinos de los dotfiles son relativos
a `$XDG_CONFIG_HOME` (por defecto `~/.config`).

## Seguridad

- Rechaza ejecutarse como `root`.
- No ejecuta comandos desde cadenas interpretadas por una shell.
- No ejecuta scripts ni código arbitrario procedente de un rice.
- Bloquea rutas absolutas, `..`, enlaces simbólicos y destinos dentro de la
  propia configuración de RiceKit.
- Crea un respaldo antes de escribir y pide confirmación (salvo `--yes`).
- Incluye `--dry-run` y un bloqueo que impide aplicaciones simultáneas.
- Avisa cuando una configuración contiene mecanismos de ejecución automática.
- Registra cada operación en `transactions/` y en `logs/ricekit.log`.

La validación **no garantiza** que los dotfiles sean seguros: usa únicamente
rices locales de confianza.

### Limitaciones conocidas de v0.1.1

- Solo se restauran permisos (`0o777`), mtime y contenido. No se restauran
  propietarios (UID/GID), ACL, atributos extendidos ni bits setuid/setgid/sticky.
- No se promete atomicidad global del sistema de archivos ni del escritorio:
  la recuperación se basa en transacciones persistentes y acciones
  compensatorias.
- Solo se detienen procesos iniciados por RiceKit y verificados mediante su
  PID y la variable `RICEKIT_MANAGED`; los componentes bajo demanda e
  interactivos (Rofi, Kitty) nunca se cierran automáticamente.
- Sin sesión de Hyprland no se puede recargar ni verificar el compositor; se
  informa explícitamente de la limitación.
- Los archivos con modificaciones manuales bloquean apply/rollback hasta que
  el usuario los resuelva.
- No se instalan ni desinstalan paquetes, no hay interfaz gráfica ni acceso a
  red.

## Arquitectura

La CLI solo interpreta argumentos y muestra resultados. Toda la lógica está
en la biblioteca `ricekit`:

```
CLI (src/cli.rs, src/main.rs)
        |
        v
CORE (src/core/)  ---  MANIFEST (src/manifest/)
        |                  parser / schema / validator
        +--- SYSTEM (src/system/) --- packages / filesystem / process
        |
        +--- ADAPTERS (src/adapters/) --- hyprland / waybar / rofi /
                                          kitty / hyprpaper / cava
```

Ver [docs/architecture.md](docs/architecture.md) y
[docs/manifest-spec.md](docs/manifest-spec.md).

## Desarrollo

```sh
cargo test
cargo clippy --all-targets
cargo build --release
```

## Licencia

MIT. Ver [LICENSE](LICENSE).
