# Formato de paquete remoto (v0.3.0)

Formato inicial: `tar.zst`, un único rice por archivo.

## Contenido esperado

```
rice.toml
README.md          (opcional)
preview.webp       (opcional)
dotfiles/          (requerido por el manifiesto)
wallpapers/        (opcional)
```

No se permite un directorio raíz contenedor adicional: los archivos deben
estar directamente en la raíz del archivo tar.

## Prohibido

- Respaldos personales, estado interno de RiceKit, claves privadas.
- Enlaces simbólicos, enlaces duros, dispositivos, FIFOs, sockets.
- Bits setuid/setgid/sticky.
- Rutas absolutas, `..`, separadores `\`, rutas duplicadas.
- Propietarios y metadatos extendidos del archivo: se ignoran.

## Límites

| Recurso | Límite |
| --- | --- |
| Manifiesto | 1 MiB |
| Archivo comprimido | 512 MiB |
| Contenido descomprimido | 1 GiB |
| Archivos por paquete | 20000 |
| Profundidad | 32 niveles |
| Entradas por catálogo | 10000 |
| Catálogo | 16 MiB |
| Redirecciones HTTP | 3 |

La extracción se realiza en un directorio de stagingcontrolado, con
validación de cada entrada antes de escribir. Los permisos de archivos
extraídos son `0600` y de directorios `0755`.

## Herramientas

```
ricectl pack ./tokyo-night ./tokyo-night-1.0.0.tar.zst
ricectl repo build ./packages/ ./output/
```

La firma y generación de claves se delegan a herramientas externas.
