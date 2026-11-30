#!/usr/bin/env python3
"""Create valid Hyprland 0.57 Lua test rices with runtime assertions."""

import os, shutil

ROOT = "/home/Isaac/ricekit/validation/v0.6.2/fixtures-lua"

RICES = [
    ("rice-a", 8, 16, 2),
    ("rice-b", 12, 24, 4),
    ("rice-c", 2, 4, 1),
]

LUA = """-- RiceKit test configuration for {name}
hl.config({{
  general = {{
    gaps_in = {gaps_in},
    gaps_out = {gaps_out},
    border_size = {border},
  }},
  input = {{
    kb_layout = "us",
  }},
  misc = {{
    disable_hyprland_logo = true,
  }},
}})
-- Emergency terminal access and compositor recovery.
hl.bind("SUPER + Return", function() hl.exec("kitty") end)
hl.bind("SUPER + Q", function() hl.exec("hyprctl exit") end)
"""

MANIFEST = """schema_version = 1

[rice]
id = "{name}"
name = "{title}"
version = "1.0.0"
author = "RiceKit Test Suite"
description = "Valid Lua compositor test rice for the disposable Hyprland session"
license = "GPL-3.0-or-later"
tags = ["test", "lua"]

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

shutil.rmtree(ROOT, ignore_errors=True)
for name, gaps_in, gaps_out, border in RICES:
    base = os.path.join(ROOT, name)
    os.makedirs(os.path.join(base, "dotfiles", "hypr"), exist_ok=True)
    with open(os.path.join(base, "dotfiles", "hypr", "hyprland.lua"), "w") as f:
        f.write(LUA.format(name=name, gaps_in=gaps_in, gaps_out=gaps_out, border=border))
    with open(os.path.join(base, "rice.toml"), "w") as f:
        f.write(MANIFEST.format(
            name=name,
            title=name.replace("-", " ").title(),
            gaps_in=gaps_in,
            gaps_out=gaps_out,
            border=border,
        ))

# Legacy Hyprlang package for incompatibility testing.
legacy = os.path.join(ROOT, "rice-legacy")
os.makedirs(os.path.join(legacy, "dotfiles", "hypr"), exist_ok=True)
with open(os.path.join(legacy, "dotfiles", "hypr", "hyprland.conf"), "w") as f:
    f.write("general {\n  gaps_in = 5\n  gaps_out = 10\n  border_size = 1\n}\n")
with open(os.path.join(legacy, "rice.toml"), "w") as f:
    f.write(MANIFEST.format(name="rice-legacy", title="Rice Legacy", gaps_in=5,
                            gaps_out=10, border=1)
            .replace('config_format = "lua"', 'config_format = "hyprlang"'))

# Invalid Lua fixture, kept separate from valid packages.
invalid = os.path.join(ROOT, "rice-invalid")
os.makedirs(os.path.join(invalid, "dotfiles", "hypr"), exist_ok=True)
with open(os.path.join(invalid, "dotfiles", "hypr", "hyprland.lua"), "w") as f:
    f.write("hl.config({ general = { gaps_in = 1,\n")  # unbalanced syntax
with open(os.path.join(invalid, "rice.toml"), "w") as f:
    f.write(MANIFEST.format(name="rice-invalid", title="Rice Invalid", gaps_in=1,
                            gaps_out=2, border=1))

print("created", sorted(os.listdir(ROOT)))
