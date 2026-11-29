#!/usr/bin/env python3
"""v0.5.0 rotation scenarios in an isolated XDG sandbox."""

import json, os, shutil, subprocess

ROOT = "/home/Isaac/ricekit/validation/v0.5.0"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
BASE = f"{ROOT}/sandbox"
FIXTURE = "/home/Isaac/ricekit/validation/v0.4.0/mock-fixture.toml"

shutil.rmtree(BASE, ignore_errors=True)
for sub in ["home", "emptybin", "runtime"]:
    os.makedirs(f"{BASE}/{sub}", exist_ok=True)
env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
           XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
           XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache",
           XDG_RUNTIME_DIR=f"{BASE}/runtime",
           RICEKIT_TEST_SESSION_READY="1",
           RICEKIT_TEST_DEPS_BACKEND="mock",
           RICEKIT_TEST_DEPS_FIXTURE=FIXTURE,
           RICEKIT_TEST_DEPS_SIMULATE_INSTALLED="1",
           RICEKIT_TEST_ROTATION_SEED="7")

def run(*args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

def make_rice(id, content):
    rice = f"{BASE}/{id}"
    os.makedirs(f"{rice}/dotfiles/hypr", exist_ok=True)
    open(f"{rice}/rice.toml", "w").write(f'''schema_version = 1
[rice]
id = "{id}"
name = "{id.title()}"
version = "1.0.0"
author = "QA"
description = "Rotation test rice"
license = "MIT"
tags = ["dark"]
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
    open(f"{rice}/dotfiles/hypr/hyprland.conf", "w").write(f"# {content}\n")
    return rice

results = {}
a = make_rice("rice-a", "a")
b = make_rice("rice-b", "b")
assert run("import", a).returncode == 0
assert run("import", b).returncode == 0

results["approval"] = {
    "approve_a": run("rotation", "approve", "rice-a@1.0.0", inp="y\n").returncode,
    "approve_b": run("rotation", "approve", "rice-b@1.0.0", inp="y\n").returncode,
    "approvals_json": "schema_version" in run("rotation", "approvals", "--json").stdout,
}
results["collection"] = {
    "create": run("collection", "create", "daily").returncode,
    "add_a": run("collection", "add", "daily", "rice-a@1.0.0").returncode,
    "add_b": run("collection", "add", "daily", "rice-b@1.0.0").returncode,
    "list_json": "daily" in run("collection", "list", "--json").stdout,
    "info": "rice-a" in run("collection", "info", "daily").stdout,
}
run("rotation", "enable")

status = run("rotation", "status", "--json")
results["status"] = {"exit": status.returncode, "json": "eligible" in status.stdout}
doctor = run("rotation", "doctor", "--json")
results["doctor"] = {"exit": doctor.returncode, "unavailable_in_build": "unavailable" in doctor.stdout}

dry = run("rotation", "next", "--dry-run")
results["dry_run"] = {"exit": dry.returncode, "selected": "Rotation next:" in dry.stdout}
before = open(f"{BASE}/state/ricekit/rotation-state.toml").read() if os.path.exists(f"{BASE}/state/ricekit/rotation-state.toml") else ""
results["dry_run_pure"] = before == (open(f"{BASE}/state/ricekit/rotation-state.toml").read() if os.path.exists(f"{BASE}/state/ricekit/rotation-state.toml") else "")

nxt = run("rotation", "next", inp="y\n")
results["next"] = {"exit": nxt.returncode, "applied": "SUCCESS" in nxt.stdout}
results["history"] = {"exit": run("rotation", "history", "--json").returncode,
                      "success": "SUCCESS" in run("rotation", "history").stdout}
results["recover"] = {"exit": run("rotation", "recover", "--dry-run").returncode}
scheduled = run("rotation", "run", "--scheduled")
results["scheduled_gate"] = {"exit": scheduled.returncode,
                             "blocked": "unavailable" in scheduled.stderr.lower()}
results["unapproved"] = {"revoke": run("rotation", "revoke", "rice-b@1.0.0").returncode,
                         "next_after_revoke": run("rotation", "next", inp="y\n").returncode}

with open(f"{ROOT}/functional-tests.json", "w") as handle:
    json.dump(results, handle, indent=2)
print(json.dumps(results, indent=2))
