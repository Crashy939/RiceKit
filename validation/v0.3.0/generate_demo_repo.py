#!/usr/bin/env python3
"""Generates examples/remote-repository with TEST-ONLY Ed25519 keys."""

import hashlib, json, os, shutil, subprocess
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives import serialization

ROOT = "/home/Isaac/ricekit"
DEMO = f"{ROOT}/examples/remote-repository"
BIN = f"{ROOT}/target/debug/ricectl"
TMP = "/tmp/opencode/ricekit-demo-build"

RICES = {
    "tokyo-night-1.0.0": dict(id="tokyo-night", name="Tokyo Night", version="1.0.0",
                              components=[("compositor", "hyprland"), ("bar", "waybar")],
                              files=["hypr/hyprland.conf", "waybar/config"], tags=["dark", "cyberpunk"], content="tokyo v1"),
    "tokyo-night-1.1.0": dict(id="tokyo-night", name="Tokyo Night", version="1.1.0",
                              components=[("compositor", "hyprland"), ("bar", "waybar")],
                              files=["hypr/hyprland.conf", "waybar/config"], tags=["dark", "cyberpunk"], content="tokyo v2"),
    "nord-frost-1.0.0": dict(id="nord-frost", name="Nord Frost", version="1.0.0",
                             components=[("compositor", "hyprland")],
                             files=["hypr/hyprland.conf"], tags=["dark", "minimal"], content="nord"),
    "gruvbox-1.2.0": dict(id="gruvbox", name="Gruvbox", version="1.2.0",
                          components=[("compositor", "hyprland"), ("terminal", "kitty")],
                          files=["hypr/hyprland.conf", "kitty/kitty.conf"], tags=["retro", "warm"], content="gruvbox"),
}

shutil.rmtree(DEMO, ignore_errors=True)
os.makedirs(f"{DEMO}/rices", exist_ok=True)
os.makedirs(f"{DEMO}/packages", exist_ok=True)
shutil.rmtree(TMP, ignore_errors=True)
os.makedirs(TMP, exist_ok=True)
env = dict(PATH=f"{TMP}/emptybin", HOME=TMP, XDG_CONFIG_HOME=f"{TMP}/config",
           XDG_DATA_HOME=f"{TMP}/data", XDG_STATE_HOME=f"{TMP}/state", XDG_CACHE_HOME=f"{TMP}/cache")

for folder, spec in RICES.items():
    source = f"{DEMO}/rices/{folder}"
    os.makedirs(source)
    manifest = f'''schema_version = 1
[rice]
id = "{spec['id']}"
name = "{spec['name']}"
version = "{spec['version']}"
author = "RiceKit Test"
description = "Test-only rice for the remote repository demo"
license = "MIT"
tags = [{", ".join(f'"{t}"' for t in spec['tags'])}]
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[dependencies]
[components]
'''
    for slot, name in spec["components"]:
        manifest += f'{slot} = "{name}"\n'
    for target in spec["files"]:
        path = f"{source}/dotfiles/{target}"
        os.makedirs(os.path.dirname(path), exist_ok=True)
        open(path, "w").write(f"# {spec['content']}\n")
        manifest += f'\n[[dotfiles]]\nsource = "dotfiles/{target}"\ntarget = "{target}"\n'
    open(f"{source}/rice.toml", "w").write(manifest)
    open(f"{source}/README.md", "w").write(f"# {spec['name']} {spec['version']}\n\nTest-only package.\n")
    p = subprocess.run([BIN, "pack", source, f"{DEMO}/packages/{folder}.tar.zst"], env=env,
                       capture_output=True, text=True)
    if p.returncode != 0: raise RuntimeError(p.stderr)

private = Ed25519PrivateKey.generate()
public_bytes = private.public_key().public_bytes(
    encoding=serialization.Encoding.Raw, format=serialization.PublicFormat.Raw)
public_hex = public_bytes.hex()
open(f"{DEMO}/test-key.pub", "w").write(public_hex + "\n")

packages = []
for folder, spec in RICES.items():
    archive = f"packages/{folder}.tar.zst"
    data = open(f"{DEMO}/{archive}", "rb").read()
    packages.append(f'''[[packages]]
id = "{spec['id']}"
name = "{spec['name']}"
version = "{spec['version']}"
author = "RiceKit Test"
description = "Test-only rice for the remote repository demo"
license = "MIT"
tags = [{", ".join(f'"{t}"' for t in spec['tags'])}]
distributions = ["arch"]
compositors = ["hyprland"]
components = [{", ".join(f'"{name}"' for _, name in spec['components'])}]
archive = "{archive}"
archive_sha256 = "sha256:{hashlib.sha256(data).hexdigest()}"
archive_size = {len(data)}
''')

index = '''schema_version = 1

[repository]
id = "demo"
name = "RiceKit Demo Repository"
description = "Test-only repository with throwaway keys"
sequence = 1
generated_at = "2026-11-29T00:00:00Z"
expires_at = "2099-01-01T00:00:00Z"

''' + "\n".join(packages) + "\n"
index_bytes = index.encode()
open(f"{DEMO}/index.toml", "wb").write(index_bytes)
signature = private.sign(index_bytes).hex()
open(f"{DEMO}/index.toml.sig", "w").write(signature + "\n")

open(f"{DEMO}/README.md", "w").write(f'''# RiceKit demo repository (TEST ONLY)

This directory is a fully local, synthetic remote repository for v0.3.0 tests.
The public key `test-key.pub` is a THROWAWAY key with no security value. The
private key is intentionally NOT stored in this repository.

Contents:
- `index.toml`: signed catalog (schema 1).
- `index.toml.sig`: Ed25519 signature over the exact bytes of `index.toml`.
- `test-key.pub`: 32-byte public key in hex.
- `packages/*.tar.zst`: three rices, one with two versions.

Serve locally (debug builds only allow localhost HTTP via
`RICEKIT_TEST_ALLOW_HTTP=1`; production requires HTTPS):

    cd examples/remote-repository
    python3 -m http.server 8765 --bind 127.0.0.1

Then:

    ricectl repo add demo http://127.0.0.1:8765/index.toml
    ricectl trust add demo test-key.pub
    ricectl repo sync demo
    ricectl search tokyo --remote
    ricectl download demo/tokyo-night@1.1.0

Fingerprint: `{hashlib.sha256(public_bytes).hexdigest()}`
''')

open(f"{ROOT}/validation/v0.3.0/demo-repo-info.json", "w").write(json.dumps({
    "public_key": public_hex,
    "fingerprint": hashlib.sha256(public_bytes).hexdigest(),
    "packages": sorted(RICES.keys()),
}, indent=2))
print("demo repository generated")
