# Especificación del manifiesto RiceKit v0.1.0

Todo rice es un directorio que contiene un archivo `rice.toml` en su raíz.
El campo `schema_version` identifica la versión del formato; esta versión de
RiceKit acepta únicamente `1`.

## Ejemplo completo

```toml
schema_version = 1

[rice]
id = "tokyo-night"
name = "Tokyo Night"
version = "1.0.0"
author = "Community"
description = "A dark Japanese-inspired desktop"
license = "MIT"

[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]

[dependencies]
required = ["waybar", "rofi", "kitty", "hyprpaper"]
optional = ["cava", "fastfetch"]

[components]
compositor = "hyprland"
bar = "waybar"
launcher = "rofi"
terminal = "kitty"
wallpaper = "hyprpaper"

[[dotfiles]]
source = "dotfiles/hypr"
target = "hypr"

[assets]
preview = "preview.webp"
wallpaper = "wallpapers/tokyo.png"
```

## Campos

| Campo | Tipo | Obligatorio | Descripción |
| --- | --- | --- | --- |
| `schema_version` | entero | sí | Debe ser `1`. |
| `[rice].id` | cadena | sí | `1-64` caracteres: letras minúsculas, dígitos o `-`. Sin `-` al inicio, final ni doble. |
| `[rice].name` | cadena | sí | Nombre visible. |
| `[rice].version` | cadena | sí | Se recomienda `MAJOR.MINOR.PATCH`; otro formato genera una advertencia. |
| `[rice].author` | cadena | sí | Autor del rice. |
| `[rice].description` | cadena | no | Descripción libre. |
| `[rice].license` | cadena | no | Licencia del rice. |
| `[compatibility].distributions` | lista | sí | Solo `arch` en 0.1.0. |
| `[compatibility].compositors` | lista | sí | Solo `hyprland` en 0.1.0. |
| `[dependencies].required` | lista | no | Paquetes que deben estar instalados; su ausencia impide aplicar. |
| `[dependencies].optional` | lista | no | Paquetes ausentes generan advertencias, no errores. |
| `[components]` | tabla | no | Ranuras `compositor`, `bar`, `launcher`, `terminal`, `wallpaper` y claves adicionales. |
| `[[dotfiles]]` | lista de tablas | sí (`>= 1`) | Pares `source` / `target`. |
| `[assets]` | tabla | no | `preview` y `wallpaper`. |

## Componentes admitidos

`hyprland`, `waybar`, `rofi`, `kitty`, `hyprpaper`, `cava`.

Cada valor de `[components]` debe corresponder a un adaptador registrado.
Si `components.compositor` está presente, debe aparecer también en
`compatibility.compositors`.

## Reglas de rutas

- `source` es relativo a la raíz del rice; `target` es relativo a
  `$XDG_CONFIG_HOME` (por defecto `~/.config`).
- Se rechazan rutas absolutas, `~`, barras invertidas, segmentos vacíos, `.` y
  `..`, y caracteres NUL.
- La ruta de origen no puede contener enlaces simbólicos y debe existir.
- El origen debe permanecer dentro del directorio del rice (se comprueba
  tras canonizar).
- No se permiten destinos duplicados ni anidados entre sí.
- No se puede escribir en el subdirectorio `ricekit/` de la configuración.
- Si el origen es un directorio, se copian todos sus archivos regulares
  conservando la estructura relativa; si es un archivo, se copia directamente
  en `target`.

## Dependencias

RiceKit comprueba los paquetes con `pacman -Q <nombre>` y nunca los instala.
Cuando faltan dependencias obligatorias muestra, por ejemplo:

```
Missing dependencies:

  - waybar
  - hyprpaper

Suggested installation command:

  sudo pacman -S --needed waybar hyprpaper
```

## Detección de ejecución automática

Durante la validación se buscan marcadores como `exec-once`, `exec =`,
`"exec"`, `execspawn`, `autostart` o `/bin/sh -c` en los archivos de los
dotfiles. Su presencia genera advertencias; no bloquea la aplicación, pero
recuerda que solo deben utilizarse rices locales de confianza.

## Compatibilidad hacia adelante

Un `schema_version` mayor que `1` se rechaza con un mensaje explícito en lugar
de interpretarse parcialmente. VERSIONES futuras podrán ampliar el esquema
añadiendo campos opcionales sin invalidar los manifiestos v1.
