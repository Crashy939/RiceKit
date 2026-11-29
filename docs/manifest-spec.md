# Manifest specification (rice.toml)

```toml
schema_version = 1

[rice]
id = "tokyo-night"
name = "Tokyo Night"
version = "1.0.0"
author = "Community"
description = "A dark desktop"
license = "MIT"
tags = ["dark", "minimal"]

[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]

[dependencies]
required = ["waybar", "rofi"]
optional = ["cava"]

[components]
compositor = "hyprland"
bar = "waybar"

[[dotfiles]]
source = "dotfiles/hypr"
target = "hypr"

[assets]
preview = "preview.webp"
wallpaper = "wallpapers/tokyo.png"
```

Targets are relative to `$XDG_CONFIG_HOME`. Sources are relative to the rice
root. Absolute paths, `..`, symlinks, NUL bytes and backslashes are rejected.
Dotfile targets must be unique and non-overlapping.

Supported schemas: version 1 only. Supported distributions: `arch`.
Supported compositors: `hyprland`. Supported components: `hyprland`, `waybar`,
`rofi`, `kitty`, `hyprpaper`, `cava`.

`tags` is optional and backward compatible; older manifests without it remain
valid. Package dependency names are declarative package names, never commands.

Validation warns about automatic-execution markers in dotfiles. A valid
manifest does not make a rice safe.
