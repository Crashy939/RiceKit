#!/usr/bin/env python3
"""Scale and performance measurements for the v0.2.0 local library."""

import json, os, shutil, statistics, subprocess, time

BIN = "/home/Isaac/ricekit/target/release/ricectl"
ROOT = "/home/Isaac/ricekit/validation/v0.2.0/stress"

def fresh(name):
    base = f"{ROOT}/{name}"
    shutil.rmtree(base, ignore_errors=True)
    os.makedirs(f"{base}/home", exist_ok=True)
    os.makedirs(f"{base}/emptybin", exist_ok=True)
    env = dict(PATH=f"{base}/emptybin", HOME=f"{base}/home",
               XDG_CONFIG_HOME=f"{base}/config", XDG_DATA_HOME=f"{base}/data",
               XDG_STATE_HOME=f"{base}/state", XDG_CACHE_HOME=f"{base}/cache")
    return base, env

def make_rice(base, i):
    d = f"{base}/src/rice-{i}"
    os.makedirs(f"{d}/dotfiles/hypr", exist_ok=True)
    open(f"{d}/rice.toml", "w").write(f'''schema_version = 1
[rice]
id = "rice-{i}"
name = "Rice {i}"
version = "1.0.0"
author = "QA"
description = "dark minimal synthetic rice {i}"
license = "MIT"
tags = ["dark", "minimal"]
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[dependencies]
[components]
compositor = "hyprland"
[[dotfiles]]
source = "dotfiles/hypr"
target = "hypr"
''')
    open(f"{d}/dotfiles/hypr/hyprland.conf", "w").write(f"gaps_in = {i}\n")
    return d

def measured(env, *args, input=None):
    start = time.perf_counter()
    p = subprocess.run([BIN, *args], env=env, input=input, capture_output=True, text=True)
    return (time.perf_counter() - start) * 1000, p.returncode

results = {}
for count in [1, 10, 100, 1000]:
    base, env = fresh(f"n{count}")
    import_times = []
    for i in range(count):
        dt, code = measured(env, "import", make_rice(base, i))
        if code != 0: raise RuntimeError(f"import {i} failed")
        import_times.append(dt)
    list_dt, list_code = measured(env, "list")
    search_dt, search_code = measured(env, "search", "minimal")
    verify_dt, verify_code = measured(env, "verify", "--all")
    registry = f"{base}/state/ricekit/library.toml"
    results[str(count)] = {
        "import_median_ms": round(statistics.median(import_times), 2),
        "import_max_ms": round(max(import_times), 2),
        "list_ms": round(list_dt, 2),
        "search_ms": round(search_dt, 2),
        "verify_all_ms": round(verify_dt, 2),
        "registry_bytes": os.path.getsize(registry),
        "exit_codes": [list_code, search_code, verify_code],
    }

# 100 import/remove cycles on a single rice.
base, env = fresh("cycles")
source = make_rice(base, 0)
times = []
for _ in range(100):
    dt, code = measured(env, "import", source)
    assert code == 0
    times.append(dt)
    dt, code = measured(env, "remove", "rice-0", input="y\n")
    assert code == 0
results["import_remove_cycles"] = {"cycles": 100, "median_import_ms": round(statistics.median(times), 2)}

results["binary_bytes"] = os.path.getsize(BIN)
with open(f"{ROOT}/results.json", "w") as f:
    json.dump(results, f, indent=2)
print(json.dumps(results, indent=2))
