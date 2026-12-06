# Especificación de la biblioteca local (v0.2.0)

## Almacenamiento

```
$XDG_DATA_HOME/ricekit/library/
├── rices/
│   └── <rice-id>/<version>/
│       ├── rice.toml
│       ├── ricekit-integrity.toml
│       ├── dotfiles/
│       └── assets opcionales
└── staging/                 # mismo filesystem que rices/ para rename atómico

$XDG_STATE_HOME/ricekit/library.toml
$XDG_CACHE_HOME/ricekit/     # sin estado de biblioteca; solo temporales del motor
```

El directorio original de un rice nunca se usa como almacenamiento permanente:
la importación copia los archivos a `staging/` y publica con `rename`.

## Registro (`library.toml`)

```toml
schema_version = 1

[[rices]]
id = "tokyo-night"
name = "Tokyo Night"
version = "1.0.0"
author = "Community"
description = "..."
license = "MIT"
imported_at = "2026-11-28T12:00:00Z"
source_type = "local"
relative_path = "rices/tokyo-night/1.0.0"
content_hash = "sha256:..."
integrity = "verified"
favorite = false
tags = ["dark", "cyberpunk"]
components = 5
file_count = 7
size_bytes = 12345
```

El rice activo **no** se duplica en el registro: se obtiene de `state.toml`.

## Identificadores

Letras ASCII minúsculas, dígitos y guiones; máximo 64 caracteres; sin rutas,
espacios ni caracteres de control. El ID se usa como directorio, nunca el
nombre visible.

## Versiones

Se admiten versiones `MAJOR.MINOR.PATCH` con prelanzamiento opcional. La
selección por ID elige la versión estable más reciente. Si solo existen
prelanzamientos, se elige el mayor de ellos y se documenta. La comparación es
numérica, no lexicográfica.

`ricectl info` y `ricectl apply` aceptan `id@version` para selección explícita.

## Integridad

`ricekit-integrity.toml` guarda ruta, tamaño y SHA-256 de cada archivo, más un
hash agregado determinista. Se verifica tras importar, antes de aplicar y con
`ricectl verify`. Un paquete modificado se marca como inconsistente y no puede
aplicarse desde la biblioteca. La verificación no evalúa si el contenido es
seguro.

## Comandos

```
ricectl import <path> [--dry-run]
ricectl list [--verbose] [--favorites] [--compatible] [--all-versions] [--tag TAG] [--json]
ricectl search <query> [--component NAME] [--favorite] [--compatible] [--json]
ricectl info <rice> [--json]
ricectl verify <rice> | --all [--json]
ricectl remove <rice> [--all-versions]
ricectl favorite <rice>
ricectl unfavorite <rice>
ricectl export <rice> <destination>
ricectl random [--favorites] [--tag TAG] [--dry-run] [--include-current]
ricectl library check
ricectl library repair [--dry-run]
```

`ricectl apply <rice>` acepta ruta local, ID o `ID@versión`. Los comandos de
consulta pueden emitir JSON con `schema_version`.

## Límites de importación

- Manifiesto: 1 MiB.
- Archivos: 20000.
- Tamaño total: 1 GiB.
- Profundidad: 32 niveles.
- Se rechazan symlinks, hardlinks, FIFOs, sockets y dispositivos.

## Bloqueos

Orden global de adquisición: biblioteca -> estado -> configuración. `apply`,
`backup`, `rollback`, `recover`, `import`, `remove`, `export` y
`library repair` comparten este orden.
