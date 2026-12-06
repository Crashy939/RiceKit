# Tokyo Night

Example rice for RiceKit 0.1.0. It follows the standard manifest layout and
contains only plain text configuration files — no install scripts.

## Contents

- `rice.toml` — manifest describing the rice.
- `dotfiles/hypr` — Hyprland configuration.
- `dotfiles/waybar` — Waybar configuration and stylesheet.
- `dotfiles/rofi` — Rofi theme.
- `dotfiles/kitty` — Kitty configuration.
- `dotfiles/hyprpaper` — Wallpaper configuration.
- `wallpapers/tokyo.png` — Example wallpaper.
- `preview.webp` — Example preview image.

## Usage

```sh
ricectl validate ./examples/tokyo-night
ricectl info ./examples/tokyo-night
ricectl apply ./examples/tokyo-night --dry-run
ricectl apply ./examples/tokyo-night
ricectl status
ricectl rollback
```

> Only apply rices you trust. RiceKit validates paths and manifests, but it
> does not execute arbitrary code from a rice.
