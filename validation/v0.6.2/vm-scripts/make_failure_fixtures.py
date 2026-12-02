#!/usr/bin/env python3
"""Create controlled failure fixtures for DESKTOP-002."""
import os, shutil

ROOT = "/home/Isaac/ricekit/validation/v0.6.2/fixtures-failures"

MANIFEST = """schema_version = 1

[rice]
id = "{name}"
name = "{name}"
version = "1.0.0"
author = "RiceKit Test Suite"
description = "Controlled failure fixture: {purpose}"
license = "GPL-3.0-or-later"
tags = ["test", "failure"]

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

[[dotfiles]]
source = "dotfiles/hypr/hyprland.lua"
target = "hypr/hyprland.lua"
"""

FIXTURES = {
    "fail-lua-syntax": ("invalid Lua syntax", "hl.config({ general = { gaps_in = 8,\n", 8, 16, 2),
    "fail-invalid-option": ("invalid compositor option", "hl.config({ general = { gaps_in = 8, gaps_out = 16, border_size = 999 } })\n", 8, 16, 2),
    "fail-missing-module": ("missing Lua module", 'require("ricekit_missing_module")\nhl.config({ general = { gaps_in = 8, gaps_out = 16, border_size = 2 } })\n', 8, 16, 2),
    "fail-runtime-mismatch": ("runtime assertion mismatch", "hl.config({ general = { gaps_in = 8, gaps_out = 16, border_size = 2 } })\n", 12, 16, 2),
}

shutil.rmtree(ROOT, ignore_errors=True)
for name, (purpose, lua, gaps_in, gaps_out, border) in FIXTURES.items():
    base = os.path.join(ROOT, name)
    os.makedirs(os.path.join(base, "dotfiles", "hypr"), exist_ok=True)
    open(os.path.join(base, "dotfiles", "hypr", "hyprland.lua"), "w").write(lua)
    open(os.path.join(base, "rice.toml"), "w").write(
        MANIFEST.format(name=name, purpose=purpose, gaps_in=gaps_in, gaps_out=gaps_out, border=border)
    )

# FAIL-007: the real Waybar executable receives a controlled configuration
# that it cannot parse. The system executable is never replaced.
name = "fail-waybar-real"
base = os.path.join(ROOT, name)
os.makedirs(os.path.join(base, "dotfiles", "hypr"), exist_ok=True)
os.makedirs(os.path.join(base, "dotfiles", "waybar"), exist_ok=True)
open(os.path.join(base, "dotfiles", "hypr", "hyprland.lua"), "w").write(
    'hl.config({ general = { gaps_in = 5, gaps_out = 20, border_size = 1 } })\n'
)
open(os.path.join(base, "dotfiles", "waybar", "config"), "w").write(
    '{ "layer": "top", "modules-left": ["clock"],\n'
)
manifest = MANIFEST.format(
    name=name, purpose="real Waybar invalid configuration", gaps_in=5, gaps_out=20, border=1
).replace(
    '[components]\ncompositor = "hyprland"\n',
    '[components]\ncompositor = "hyprland"\nbar = "waybar"\n'
) + """
[[dotfiles]]
source = "dotfiles/waybar/config"
target = "waybar/config"
"""
open(os.path.join(base, "rice.toml"), "w").write(manifest)

print("created", sorted(os.listdir(ROOT)))
