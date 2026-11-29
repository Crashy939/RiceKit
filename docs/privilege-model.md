# Modelo de privilegios (v0.4.0)

- `ricectl` se niega a ejecutarse como root.
- No hay binarios setuid, servicios privilegiados ni modificaciones de
  sudoers.
- No se almacenan contraseñas ni se leen desde entrada estándar por RiceKit.
- La elevación se limita a un único proceso: `/usr/bin/sudo /usr/bin/pacman ...`.
- No se usa `sudo -E`; se heredan solo stdin/stdout/stderr.
- Las rutas de `sudo` y `pacman` son fijas y no provienen del manifiesto ni de
  un catálogo remoto.
- La instalación privilegiada automática está **deshabilitada por defecto**
  (`[dependencies] privileged_installation = false`) porque las verificaciones
  críticas de root/ENOSPC/TLS real continúan pendientes.
- Cuando está deshabilitada, RiceKit muestra el comando manual sugerido.
- Incluso habilitada, se exige confirmación explícita del usuario.
- No se eliminan paquetes ni se modifica `pacman.conf`.
