#!/usr/bin/env python3
"""Create A/B/C fixtures for content-aware component preservation (LIFE-002/003).

Rice C manages a Waybar configuration byte-identical to Rice B (config and
stylesheet) while changing only the Hyprland appearance. That proves that a
changed compositor does not reload or restart an unchanged Waybar.
"""
import os
import shutil

ROOT = "/home/Isaac/ricekit/validation/v0.6.2/fixtures-preserve"

MANIFEST = """schema_version = 1

[rice]
id = "{name}"
name = "{name}"
version = "1.0.0"
author = "RiceKit Test Suite"
description = "Preservation fixture: {desc}"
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
bar = "waybar"
terminal = "kitty"

[[dotfiles]]
source = "dotfiles/hypr/hyprland.lua"
target = "hypr/hyprland.lua"

[[dotfiles]]
source = "dotfiles/waybar"
target = "waybar"

[[dotfiles]]
source = "dotfiles/kitty/kitty.conf"
target = "kitty/kitty.conf"
"""

WAYBAR_A = """{
  "layer": "top",
  "position": "top",
  "height": 30,
  "spacing": 4,
  "modules-left": ["clock"],
  "clock": { "format": "{:%H:%M}" }
}
"""

WAYBAR_B = """{
  "layer": "bottom",
  "position": "bottom",
  "height": 34,
  "spacing": 6,
  "modules-left": ["clock"],
  "clock": { "format": "{:%H:%M}" }
}
"""

STYLE_A = """* { font-family: monospace; font-size: 12px; }
window#waybar { background: #101010; color: #eeeeee; }
"""

STYLE_B = """* { font-family: monospace; font-size: 13px; }
window#waybar { background: #202020; color: #ffffff; }
"""

LUA = 'hl.config({{ general = {{ gaps_in = {g}, gaps_out = {o}, border_size = {b} }} }})\n'
KITTY = "font_size 12\n"

CONFIGS = [
    ("preserve-a", 8, 16, 2, "waybar top, gaps 8/16/2", WAYBAR_A, STYLE_A),
    ("preserve-b", 12, 24, 4, "waybar bottom, gaps 12/24/4", WAYBAR_B, STYLE_B),
    ("preserve-c", 2, 4, 1, "same waybar as B, gaps 2/4/1", WAYBAR_B, STYLE_B),
]

shutil.rmtree(ROOT, ignore_errors=True)
for name, g, o, b, desc, waybar, style in CONFIGS:
    base = os.path.join(ROOT, name)
    os.makedirs(os.path.join(base, "dotfiles", "hypr"), exist_ok=True)
    os.makedirs(os.path.join(base, "dotfiles", "waybar"), exist_ok=True)
    os.makedirs(os.path.join(base, "dotfiles", "kitty"), exist_ok=True)
    open(os.path.join(base, "dotfiles", "hypr", "hyprland.lua"), "w").write(
        LUA.format(g=g, o=o, b=b)
    )
    open(os.path.join(base, "dotfiles", "waybar", "config"), "w").write(waybar)
    open(os.path.join(base, "dotfiles", "waybar", "style.css"), "w").write(style)
    open(os.path.join(base, "dotfiles", "kitty", "kitty.conf"), "w").write(KITTY)
    open(os.path.join(base, "rice.toml"), "w").write(
        MANIFEST.format(
            name=name, desc=desc, gaps_in=g, gaps_out=o, border=b
        )
    )

# Byte-identical Waybar payload for B and C is a hard requirement.
for relative in ("config", "style.css"):
    b_bytes = open(os.path.join(ROOT, "preserve-b", "dotfiles", "waybar", relative), "rb").read()
    c_bytes = open(os.path.join(ROOT, "preserve-c", "dotfiles", "waybar", relative), "rb").read()
    assert b_bytes == c_bytes, f"B and C differ in waybar/{relative}"
print("created", sorted(os.listdir(ROOT)))
