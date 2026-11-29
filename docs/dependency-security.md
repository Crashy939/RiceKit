# Seguridad de dependencias (v0.4.0)

## Validación de entradas

Los nombres de paquetes se validan antes de construir cualquier operación:
solo letras/dígitos ASCII iniciales y `+ _ - .` después; longitud máxima 80;
se rechazan guiones iniciales, rutas, URLs, espacios, saltos de línea,
caracteres de control, comandos y argumentos adicionales. Los identificadores
`repositorio/paquete` se validan por separado.

## Frontera remoto/privilegios

Un catálogo firmado **no** autoriza instalaciones. Solo puede proponer nombres
de paquetes. Las opciones, rutas, repositorios y claves de Pacman nunca se
toman del contenido remoto.

## Repositorios permitidos

Solo repositorios oficiales de Arch definidos en la política local. Si
`pacman.conf` contiene repositorios personalizados o desactiva firmas, la
instalación automatizada se bloquea y se ofrece el procedimiento manual.
Las claves Ed25519 de RiceKit son independientes de las claves de firma de
paquetes de Arch.

## Actualizaciones parciales

Prohibidas. No se ejecuta `-Sy` ni `-Syy` junto con paquetes. Si existen
indicios de que el sistema necesita una actualización completa, se detiene y
se recomienda `sudo pacman -Syu`.

## Rollback

El rollback de un rice restaura configuraciones, permisos, inventario y
componentes. **Nunca desinstala paquetes**: otros rices o el usuario pueden
depender de ellos. Si la instalación de dependencias termina pero la
aplicación falla, los paquetes se conservan y solo se revierten las
configuraciones gestionadas.

## Persistencia y recuperación

Las transacciones de dependencias se registran de forma atómica en
`dependency-transactions/`. Si RiceKit termina de forma inesperada, `deps
recover` detecta la operación pendiente, consulta el estado real y reconcilia
sus registros de forma idempotente. Nunca elimina `db.lck` ni finaliza Pacman.
