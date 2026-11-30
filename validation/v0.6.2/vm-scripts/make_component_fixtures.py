#!/usr/bin/env python3
"""Create component lifecycle fixtures for DESKTOP-003."""
import os, shutil

ROOT = "/home/Isaac/ricekit/validation/v0.6.2/fixtures-components"

MANIFEST = """schema_version = 1

[rice]
id = "{name}"
name = "{name}"
version = "1.0.0"
author = "RiceKit Test Suite"
description = "Component lifecycle fixture: {desc}"
license = "GPL-3.0-or-later"
tags = ["test", "components"]

[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]

[compatibility.hyprland]
config_format = "lua"
minimum_version = "0.57.0"

[compatibility.hyprland.runtime]
gaps_in = {gaps_in}
gaps_out = {gaps_out}
border_size = {border}

[dependencies]
required = []
optional = []

[components]
compositor = "hyprland"
{extra_components}
{dotfiles}
"""

WAYBAR = '{ "layer": "top", "height": 30, "modules-left": ["clock"] }\n'
HYPRPAPER = 'wallpaper = ,/home/tester/.config/hypr/wall.png\n'
KITTY = 'font_size 12\n'
LUA = 'hl.config({{ general = {{ gaps_in = {g}, gaps_out = {o}, border_size = {b} }} }})\n'

CONFIGS = [
    ("comp-a", 8, 16, 2, 'bar = "waybar"\nwallpaper = "hyprpaper"\nterminal = "kitty"\n', True, True, True),
    ("comp-b", 12, 24, 4, 'bar = "waybar"\nwallpaper = "hyprpaper"\nterminal = "kitty"\n', True, True, True),
    ("comp-c", 2, 4, 1, 'terminal = "kitty"\n', False, False, True),
]

shutil.rmtree(ROOT, ignore_errors=True)
for name, g, o, b, components, waybar, hyprpaper, kitty in CONFIGS:
    base = os.path.join(ROOT, name)
    os.makedirs(os.path.join(base, "dotfiles", "hypr"), exist_ok=True)
    open(os.path.join(base, "dotfiles", "hypr", "hyprland.lua"), "w").write(LUA.format(g=g, o=o, b=b))
    dotfiles = '[[dotfiles]]\nsource = "dotfiles/hypr/hyprland.lua"\ntarget = "hypr/hyprland.lua"\n'
    if waybar:
        os.makedirs(os.path.join(base, "dotfiles", "waybar"), exist_ok=True)
        open(os.path.join(base, "dotfiles", "waybar", "config"), "w").write(WAYBAR)
        dotfiles += '\n[[dotfiles]]\nsource = "dotfiles/waybar/config"\ntarget = "waybar/config"\n'
    if hyprpaper:
        os.makedirs(os.path.join(base, "dotfiles", "hyprpaper"), exist_ok=True)
        open(os.path.join(base, "dotfiles", "hyprpaper", "hyprpaper.conf"), "w").write(HYPRPAPER)
        dotfiles += '\n[[dotfiles]]\nsource = "dotfiles/hyprpaper/hyprpaper.conf"\ntarget = "hyprpaper/hyprpaper.conf"\n'
    if kitty:
        os.makedirs(os.path.join(base, "dotfiles", "kitty"), exist_ok=True)
        open(os.path.join(base, "dotfiles", "kitty", "kitty.conf"), "w").write(KITTY)
        dotfiles += '\n[[dotfiles]]\nsource = "dotfiles/kitty/kitty.conf"\ntarget = "kitty/kitty.conf"\n'
    open(os.path.join(base, "rice.toml"), "w").write(MANIFEST.format(
        name=name, desc=f"gaps {g}/{o} border {b}", extra_components=components, dotfiles=dotfiles,
        gaps_in=g, gaps_out=o, border=b))
print("created", sorted(os.listdir(ROOT)))
