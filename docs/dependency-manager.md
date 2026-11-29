# Gestor de dependencias (v0.4.0)

RiceKit coordina a Pacman; no lo sustituye. Los manifiestos declaran nombres
de paquetes, nunca comandos ni opciones del gestor.

## Comandos

```
ricectl deps check <rice> [--json]
ricectl deps info <rice>
ricectl deps list <rice>
ricectl deps plan <rice> [--include-optional] [--json]
ricectl deps install <rice> [--dry-run] [--include-optional]
ricectl deps unused [--json]
ricectl deps history [--verbose] [--id <id>]
ricectl deps recover [--dry-run]
ricectl apply <rice> --install-deps [--dry-run]
```

## Flujo de `deps install`

1. Resolver el rice (ruta, ID o `ID@versión`) y verificar integridad.
2. Obtener requisitos declarados y deduplicarlos.
3. Consultar una sola vez el inventario de paquetes instalados.
4. Resolver disponibilidad y procedencia con Pacman.
5. Generar un plan con tamaños, advertencias y necesidad de autorización.
6. Mostrar el plan y pedir confirmación explícita.
7. Registrar una transacción de dependencias.
8. Elevar privilegios únicamente para la operación de Pacman.
9. Verificar el estado real de los paquetes tras la instalación.
10. Actualizar el inventario informativo de RiceKit.

## Estados

`INSTALLED`, `MISSING`, `AVAILABLE`, `UNAVAILABLE`, `VERSION_MISMATCH`,
`PROVIDED`, `AMBIGUOUS_PROVIDER`, `UNSUPPORTED_SOURCE`, `UNKNOWN`.

## Opcionales

Las dependencias opcionales no se instalan salvo `--include-optional`. Su
ausencia nunca impide aplicar un rice si son realmente opcionales.

## Actualizaciones parciales

RiceKit nunca ejecuta `pacman -Sy`, `-Syy` ni combina una actualización de
bases de datos con la instalación de un paquete. Si el sistema requiere
mantenimiento, se informa y se recomienda `sudo pacman -Syu` gestionado por el
usuario.

## Almacenamiento

```
$XDG_STATE_HOME/ricekit/dependencies.toml
$XDG_STATE_HOME/ricekit/dependency-transactions/
```
