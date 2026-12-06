# Recuperación y transacciones (v0.1.1)

## Comandos

```sh
ricectl status --verbose          # estado, componentes, inventario y transacciones pendientes
ricectl transactions              # historial
ricectl transactions --id <id>    # detalle de una transacción
ricectl recover --dry-run         # plan de recuperación sin cambios
ricectl recover                   # ejecuta la recuperación (idempotente)
ricectl rollback --dry-run        # plan de restauración sin cambios
```

## Fases

`PREPARING`, `BACKING_UP`, `BACKUP_COMPLETE`, `APPLYING_FILES`,
`ACTIVATING_COMPONENTS`, `VERIFYING`, `COMMITTING`, `COMMITTED`,
`ROLLING_BACK`, `ROLLED_BACK`, `RECOVERY_REQUIRED`, `ABORTED`.

Una transacción en fase no terminal bloquea nuevas operaciones de escritura.
`ricectl recover` restaura el backup asociado, reaplica el estado confirmado
anterior y marca la transacción como `ROLLED_BACK` o `ABORTED`.

## Recuperación manual

Si la recuperación automática falla, `ricectl` muestra la ruta exacta del
backup. Para restaurar a mano:

```sh
ricectl backups
ricectl rollback <backup-id>
ricectl recover
```

Para inspeccionar el contenido del respaldo:

```sh
cat "$XDG_DATA_HOME/ricekit/backups/<backup-id>/metadata.toml"
cat "$XDG_DATA_HOME/ricekit/backups/<backup-id>/file-metadata.toml"
```

## Limitaciones

- No se restauran UID/GID, ACL ni atributos extendidos.
- Los bits setuid/setgid/sticky se descartan deliberadamente.
- Los componentes iniciados por otros mecanismos (systemd, Hyprland) no se
  detienen: se informa como `RunningUnmanaged`.
- La recuperación no puede recrear un estado de ejecución que no fue
  registrado.
