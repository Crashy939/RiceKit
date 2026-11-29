# Backends de gestores de paquetes

## Interfaz

`dependencies::backends::PackageManager` expone:

- `name`
- `is_available`
- `installed_packages`
- `resolve`
- `plan_install`
- `verify`
- `install` (solo tras política y autorización)

La interfaz permite añadir futuros gestores sin modificar la CLI ni el motor.

## Pacman

- Consulta única `pacman -Q` para el inventario.
- `pacman -Si` para disponibilidad, repositorio y tamaños.
- Instalación: `/usr/bin/sudo /usr/bin/pacman -S --needed -- <paquetes>`.
- Sin `--noconfirm`, sin `-Sy`, sin shell, sin `-E`.
- Entrada estándar heredada para que sudo y Pacman gestionen sus propias
  autenticación y confirmación.
- Bloqueo si existe `/var/lib/pacman/db.lck`.
- Política de repositorios: solo core/extra/multilib/testing/community y
  firma obligatoria.

## Backend simulado

Existe **únicamente en compilaciones de depuración** y se activa con
`RICEKIT_TEST_DEPS_BACKEND=mock` y `RICEKIT_TEST_DEPS_FIXTURE=<archivo>`.
El binario release no contiene este backend ni sus variables de control.

No se implementan Apt, DNF, Zypper, Nix, Flatpak, AUR ni Yay/Paru.
