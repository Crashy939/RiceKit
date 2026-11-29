#!/usr/bin/env python3
"""Interrupt rotation at critical phases and verify recovery."""

import json, os, shutil, signal, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.5.0"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
FIXTURE = "/home/Isaac/ricekit/validation/v0.4.0/mock-fixture.toml"

def setup(base):
    shutil.rmtree(base, ignore_errors=True)
    for sub in ["home", "emptybin", "runtime"]:
        os.makedirs(f"{base}/{sub}", exist_ok=True)
    env = dict(PATH=f"{base}/emptybin", HOME=f"{base}/home",
               XDG_CONFIG_HOME=f"{base}/config", XDG_DATA_HOME=f"{base}/data",
               XDG_STATE_HOME=f"{base}/state", XDG_CACHE_HOME=f"{base}/cache",
               XDG_RUNTIME_DIR=f"{base}/runtime", RICEKIT_TEST_SESSION_READY="1",
               RICEKIT_TEST_DEPS_BACKEND="mock", RICEKIT_TEST_DEPS_FIXTURE=FIXTURE,
               RICEKIT_TEST_DEPS_SIMULATE_INSTALLED="1")
    rice = f"{base}/rice-a"
    os.makedirs(f"{rice}/dotfiles/hypr", exist_ok=True)
    open(f"{rice}/rice.toml","w").write('''schema_version = 1
[rice]
id = "rice-a"
name = "Rice A"
version = "1.0.0"
author = "QA"
description = "test"
license = "MIT"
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
    open(f"{rice}/dotfiles/hypr/hyprland.conf","w").write("# a\n")
    def run(*args, inp=None):
        return subprocess.run([BIN,*args],env=env,input=inp,text=True,capture_output=True,timeout=120)
    assert run("import", rice).returncode == 0
    assert run("rotation","approve","rice-a@1.0.0",inp="y\n").returncode == 0
    assert run("collection","create","daily").returncode == 0
    assert run("collection","add","daily","rice-a@1.0.0").returncode == 0
    return env, run

def kill_at(env, base, hook, run):
    marker = f"{base}/{hook}.marker"
    child = subprocess.Popen([BIN,"rotation","next"], env=dict(env, RICEKIT_TEST_HOOK=hook, RICEKIT_TEST_HOOK_FILE=marker),
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    child.stdin.write("y\n"); child.stdin.close()
    deadline = time.time()+10
    while not os.path.exists(marker) and time.time()<deadline: time.sleep(0.002)
    reached = os.path.exists(marker)
    if reached: open(marker+".release","w").write("go")
    child.send_signal(signal.SIGKILL); child.wait(timeout=30)
    dry = run("rotation","recover","--dry-run")
    rec1 = run("rotation","recover")
    rec2 = run("rotation","recover")
    return {"hook_reached":reached,"exit":child.returncode,
            "pending_detected":"[PLAN]" in dry.stdout,
            "recover_exit":rec1.returncode,
            "idempotent":"No unfinished rotation operations" in rec2.stdout}

results = {}
for hook in ["rotation_selected","rotation_applying","rotation_committing"]:
    base = f"{ROOT}/interrupt-{hook}"
    env, run = setup(base)
    results[hook] = kill_at(env, base, hook, run)

with open(f"{ROOT}/rotation-recovery.json","w") as handle:
    json.dump(results, handle, indent=2)
print(json.dumps(results, indent=2))
