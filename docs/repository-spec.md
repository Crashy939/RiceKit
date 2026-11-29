# Formato de repositorio remoto (v0.3.0)

## Catálogo `index.toml`

```toml
schema_version = 1

[repository]
id = "demo"
name = "Demo Repository"
description = "..."
sequence = 1
generated_at = "2026-11-29T00:00:00Z"
expires_at = "2099-01-01T00:00:00Z"

[[packages]]
id = "tokyo-night"
name = "Tokyo Night"
version = "1.1.0"
author = "Community"
description = "..."
license = "MIT"
tags = ["dark", "cyberpunk"]
distributions = ["arch"]
compositors = ["hyprland"]
components = ["hyprland", "waybar"]
archive = "packages/tokyo-night-1.1.0.tar.zst"
archive_sha256 = "sha256:..."
archive_size = 4500000
```

Reglas:

- `schema_version` debe ser `1`.
- `sequence` nunca debe disminuir. Un mismo sequence con contenido distinto se
  rechaza.
- `expires_at` se compara con la hora UTC local; un catálogo expirado no
  permite descargas, aunque sí búsquedas informativas.
- Las rutas relativas se resuelven contra la URL del catálogo, nunca contra
  el directorio de trabajo. No se aceptan rutas que cambien de origen.
- `archive_sha256` puede llevar prefijo `sha256:` o ser hexadecimal puro.
- Tamaño máximo del catálogo: 16 MiB; entradas: 10000.

## Firma

El archivo `index.toml.sig` contiene 64 bytes en hexadecimal (128 caracteres).
La firma Ed25519 cubre **los bytes exactos** de `index.toml`, no una
reconstrucción TOML. La clave pública se registra con `ricectl trust add`.

## Identidad

`repository/package@version`. Dos repositorios pueden publicar el mismo ID y
versión; RiceKit no asume que sean el mismo contenido. La biblioteca local es
inmutable: si el contenido difiere, la importación se rechaza.

## Almacenamiento

- Repositorios: `$XDG_CONFIG_HOME/ricekit/repositories.toml`
- Claves: `$XDG_CONFIG_HOME/ricekit/trusted-keys/keys.toml`
- Estado remoto: `$XDG_STATE_HOME/ricekit/remote-state.toml`
- Procedencia: `$XDG_STATE_HOME/ricekit/provenance.toml`
- Catálogos en caché: `$XDG_CACHE_HOME/ricekit/remote/catalogs/`
- Descargas y staging: `$XDG_CACHE_HOME/ricekit/remote/`
