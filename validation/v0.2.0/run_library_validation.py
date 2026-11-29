#!/usr/bin/env python3
"""Reproducible local-library validation for RiceKit v0.2.0."""

import hashlib, json, os, shutil, signal, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.2.0"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
BASE = f"{ROOT}/sandbox"

def fresh():
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(f"{BASE}/home", exist_ok=True)
    os.makedirs(f"{BASE}/emptybin", exist_ok=True)
    env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
               XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
               XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache")
    return env

def run(env, *args, input=None):
    return subprocess.run([BIN, *args], env=env, input=input, text=True,
                          capture_output=True, timeout=120)

def make_rice(id, version, files, components, tags, content="a"):
    d = f"{BASE}/source-{id}-{version}"
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    manifest = f'''schema_version = 1
[rice]
id = "{id}"
name = "{id.title()}"
version = "{version}"
author = "QA"
description = "Synthetic rice for local library tests"
license = "MIT"
tags = [{", ".join(f'"{tag}"' for tag in tags)}]
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[dependencies]
[components]
'''
    for slot, name in components:
        manifest += f'{slot} = "{name}"\n'
    for target in files:
        src = f"{d}/dotfiles/{target}"
        os.makedirs(os.path.dirname(src), exist_ok=True)
        open(src, "w").write(f"{content}-{target}\n")
        manifest += f'\n[[dotfiles]]\nsource = "dotfiles/{target}"\ntarget = "{target}"\n'
    open(f"{d}/rice.toml", "w").write(manifest)
    return d

def tree_hash(config):
    h = hashlib.sha256()
    for dp, dns, fns in os.walk(config):
        dns[:] = [d for d in dns if d != "ricekit"]
        for n in sorted(fns):
            p = os.path.join(dp, n)
            h.update(os.path.relpath(p, config).encode())
            h.update(open(p, "rb").read())
    return h.hexdigest()

env = fresh()
rices = {
    "rice-a": make_rice("tokyo-night", "1.0.0",
        ["hypr/hyprland.conf", "waybar/config", "rofi/config.rasi", "kitty/kitty.conf", "hyprpaper/hyprpaper.conf"],
        [("compositor","hyprland"),("bar","waybar"),("launcher","rofi"),("terminal","kitty"),("wallpaper","hyprpaper")],
        ["dark", "cyberpunk"]),
    "rice-b": make_rice("nord-frost", "1.0.0",
        ["hypr/hyprland.conf", "waybar/config", "kitty/kitty.conf"],
        [("compositor","hyprland"),("bar","waybar"),("terminal","kitty")],
        ["dark", "minimal"], content="b"),
    "rice-c": make_rice("gruvbox", "1.2.0",
        ["hypr/hyprland.conf", "waybar/config", "rofi/config.rasi", "kitty/kitty.conf"],
        [("compositor","hyprland"),("bar","waybar"),("launcher","rofi"),("terminal","kitty")],
        ["retro", "warm"], content="c"),
}
v11 = make_rice("tokyo-night", "1.1.0", ["hypr/hyprland.conf"], [("compositor","hyprland")], ["dark"], content="v11")
v2beta = make_rice("tokyo-night", "2.0.0-beta.1", ["hypr/hyprland.conf"], [("compositor","hyprland")], ["dark"], content="beta")

results = {}

# Import dry-run must not create anything.
dry = run(env, "import", rices["rice-a"], "--dry-run")
results["import_dry_run"] = {"exit": dry.returncode, "has_create": "[OK]" in dry.stdout,
                             "registry_exists": os.path.exists(f"{BASE}/state/ricekit/library.toml")}

for name, path in [("rice-a", rices["rice-a"]), ("rice-b", rices["rice-b"]),
                   ("rice-c", rices["rice-c"]), ("tokyo-1.1.0", v11), ("tokyo-beta", v2beta)]:
    p = run(env, "import", path)
    if p.returncode != 0: raise RuntimeError(f"import {name}: {p.stderr}")
results["imports"] = {"count": 5}

# Duplicate idempotence and content conflict.
dup = run(env, "import", rices["rice-a"])
conflict_src = make_rice("tokyo-night", "1.0.0", ["hypr/hyprland.conf"], [("compositor","hyprland")], ["dark"], content="different")
conflict = run(env, "import", conflict_src)
results["duplicates"] = {"idempotent_exit": dup.returncode, "idempotent_message": "already imported" in dup.stdout,
                         "conflict_exit": conflict.returncode, "conflict_message": "conflict" in conflict.stderr.lower()}

# Queries.
listing = run(env, "list")
search = run(env, "search", "DARK")
search_tag = run(env, "search", "retro")
info = run(env, "info", "tokyo-night")
info_json = run(env, "info", "tokyo-night", "--json")
json_obj = json.loads(info_json.stdout) if info_json.returncode == 0 else {}
results["queries"] = {
    "list_exit": listing.returncode, "list_lines": len(listing.stdout.strip().splitlines()),
    "search_dark_exit": search.returncode, "search_tag_retro": "gruvbox" in search_tag.stdout,
    "info_latest_version": "1.1.0" in info.stdout,
    "json_schema": json_obj.get("schema_version"),
}

# Favorite and verification.
fav = run(env, "favorite", "tokyo-night")
fav_list = run(env, "list", "--favorites")
verify_all = run(env, "verify", "--all")
results["favorites_and_integrity"] = {"favorite_exit": fav.returncode,
                                      "favorite_listed": "tokyo-night" in fav_list.stdout,
                                      "verify_exit": verify_all.returncode,
                                      "verified_count": verify_all.stdout.count("Package integrity verified")}

# Apply by ID, switch, rollback chain.
os.makedirs(f"{BASE}/config/hypr", exist_ok=True)
open(f"{BASE}/config/hypr/hyprland.conf", "w").write("original\n")
initial = tree_hash(f"{BASE}/config")
for spec in ["tokyo-night", "nord-frost", "gruvbox"]:
    p = run(env, "apply", spec, "--yes")
    if p.returncode != 0: raise RuntimeError(f"apply {spec}: {p.stderr}")
active_after_three = run(env, "status").stdout
active_remove = run(env, "remove", "gruvbox", input="y\n")
for _ in range(3):
    p = run(env, "rollback")
    if p.returncode != 0: raise RuntimeError(p.stderr)
results["apply_and_rollback"] = {
    "active_after_gruvbox": "gruvbox" in active_after_three,
    "final_hash_matches": tree_hash(f"{BASE}/config") == initial,
}

# Inactive removal protection (the applied rice was removed while active above).
inactive_remove = run(env, "remove", "tokyo-night@2.0.0-beta.1", input="y\n")
results["removal"] = {"active_exit": active_remove.returncode,
                      "active_protected": "active" in active_remove.stderr.lower(),
                      "inactive_exit": inactive_remove.returncode}

# Export and library check/repair.
export_dir = f"{BASE}/exports"
os.makedirs(export_dir, exist_ok=True)
export = run(env, "export", "tokyo-night", export_dir)
check = run(env, "library", "check")
repair_dry = run(env, "library", "repair", "--dry-run")
results["maintenance"] = {"export_exit": export.returncode,
                          "exported_files": len(os.listdir(f"{export_dir}/tokyo-night/1.1.0")) if os.path.isdir(f"{export_dir}/tokyo-night/1.1.0") else 0,
                          "check_exit": check.returncode, "repair_dry_exit": repair_dry.returncode}

# Random selection dry-run.
rand = run(env, "random", "--dry-run")
results["random"] = {"exit": rand.returncode, "selected": "Selected:" in rand.stdout, "no_changes": "No files were modified" in rand.stdout}

# Concurrency: 100 import cycles with 4 processes for the same rice.
concurrent_ok = 0
for _ in range(100):
    procs = [subprocess.Popen([BIN, "import", rices["rice-b"]], env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) for _ in range(4)]
    for p in procs:
        p.communicate(timeout=60)
        if p.returncode == 0: concurrent_ok += 1
registry_text = open(f"{BASE}/state/ricekit/library.toml").read()
results["concurrency"] = {"cycles": 100, "processes": 4, "successful_imports": concurrent_ok,
                          "duplicate_registrations": registry_text.count('id = "nord-frost"') - 1}

# Interrupted import at a library phase: wait for hook, SIGKILL, then recover.
interrupt_src = make_rice("interrupt-rice", "1.0.0", ["hypr/hyprland.conf"], [("compositor","hyprland")], ["dark"])
marker = f"{BASE}/library-hook.marker"
child = subprocess.Popen([BIN, "import", interrupt_src], env=dict(env, RICEKIT_TEST_HOOK="library_copying", RICEKIT_TEST_HOOK_FILE=marker),
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE)
deadline = time.time() + 10
while not os.path.exists(marker) and time.time() < deadline: time.sleep(0.002)
reached = os.path.exists(marker)
if reached: open(marker + ".release", "w").write("go")
child.send_signal(signal.SIGKILL)
child.communicate(timeout=60)
recover = run(env, "recover")
results["interrupted_import"] = {"hook_reached": reached, "exit": child.returncode,
                                 "recover_exit": recover.returncode,
                                 "pending_after": "No transactions require recovery" in run(env, "recover").stdout}

os.makedirs(ROOT, exist_ok=True)
for key in ["queries", "duplicates", "favorites_and_integrity", "apply_and_rollback",
            "removal", "maintenance", "random", "concurrency", "interrupted_import", "import_dry_run"]:
    open(f"{ROOT}/{key}.json", "w").write(json.dumps(results[key], indent=2))
open(f"{ROOT}/functional-tests.json", "w").write(json.dumps(results, indent=2))
print(json.dumps(results, indent=2))
