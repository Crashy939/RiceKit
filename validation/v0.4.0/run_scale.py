#!/usr/bin/env python3
"""DEP-043: synthetic dependency-count scaling with the mock backend."""

import json, os, statistics, shutil, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.4.0"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
BASE = f"{ROOT}/scale"

shutil.rmtree(BASE, ignore_errors=True)
for sub in ["home", "emptybin"]:
    os.makedirs(f"{BASE}/{sub}", exist_ok=True)
env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
           XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
           XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache",
           RICEKIT_TEST_DEPS_BACKEND="mock", RICEKIT_TEST_DEPS_FIXTURE=f"{BASE}/fixture.toml")

fixture = ["schema_version = 1", "", "[installed]"]
for i in range(1000):
    fixture.append(f'pkg{i:04d} = "1.0.0"')
open(env["RICEKIT_TEST_DEPS_FIXTURE"], "w").write("\n".join(fixture) + "\n")

results = {}
for count in [5, 10, 50, 100, 1000]:
    rice = f"{BASE}/rice-{count}"
    os.makedirs(f"{rice}/dotfiles/hypr", exist_ok=True)
    deps = ", ".join(f'"pkg{i:04d}"' for i in range(count))
    open(f"{rice}/rice.toml", "w").write(f'''schema_version = 1
[rice]
id = "deps-{count}"
name = "Deps {count}"
version = "1.0.0"
author = "QA"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[dependencies]
required = [{deps}]
optional = []
[components]
[[dotfiles]]
source = "dotfiles/hypr"
target = "hypr"
''')
    open(f"{rice}/dotfiles/hypr/hyprland.conf", "w").write("gaps_in = 5\n")
    subprocess.run([BIN, "import", rice], env=env, capture_output=True, timeout=120)
    times = []
    for _ in range(3):
        start = time.perf_counter()
        proc = subprocess.run([BIN, "deps", "check", f"deps-{count}", "--json"], env=env, capture_output=True, timeout=120)
        times.append((time.perf_counter() - start) * 1000)
        assert proc.returncode == 0, proc.stderr
    results[str(count)] = {"median_ms": round(statistics.median(times), 2),
                           "min_ms": round(min(times), 2),
                           "max_ms": round(max(times), 2)}

open(f"{ROOT}/scale-results.json", "w").write(json.dumps(results, indent=2))
print(json.dumps(results, indent=2))
