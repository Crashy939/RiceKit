#!/usr/bin/env python3
"""DEP-021/029: interrupt a simulated dependency installation and recover."""

import json, os, shutil, signal, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.4.0"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
FIXTURE = f"{ROOT}/mock-fixture.toml"
TOKYO = "/home/Isaac/ricekit/examples/tokyo-night"
BASE = f"{ROOT}/interrupt"

shutil.rmtree(BASE, ignore_errors=True)
for sub in ["home", "emptybin"]:
    os.makedirs(f"{BASE}/{sub}", exist_ok=True)
env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
           XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
           XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache",
           RICEKIT_TEST_DEPS_BACKEND="mock", RICEKIT_TEST_DEPS_FIXTURE=FIXTURE,
           RICEKIT_TEST_DEPS_VERIFY_INSTALLED="1")

def run(*args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

assert run("import", TOKYO).returncode == 0
results = {}
for hook in ["pacman_starting", "pacman_finished"]:
    marker = f"{BASE}/{hook}.marker"
    child = subprocess.Popen([BIN, "deps", "install", "tokyo-night"],
        env=dict(env, RICEKIT_TEST_HOOK=hook, RICEKIT_TEST_HOOK_FILE=marker),
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    child.stdin.write("y\n"); child.stdin.close()
    deadline = time.time() + 10
    while not os.path.exists(marker) and time.time() < deadline:
        time.sleep(0.002)
    reached = os.path.exists(marker)
    if reached:
        open(marker + ".release", "w").write("go")
    child.send_signal(signal.SIGKILL)
    child.wait(timeout=30)
    dry = run("deps", "recover", "--dry-run")
    rec1 = run("deps", "recover")
    rec2 = run("deps", "recover")
    results[hook] = {
        "hook_reached": reached,
        "exit": child.returncode,
        "pending_detected": "reconcile" in dry.stdout.lower(),
        "recover_exit": rec1.returncode,
        "idempotent": "No dependency operations require recovery" in rec2.stdout,
        "history": run("deps", "history").returncode,
    }

with open(f"{ROOT}/installation-recovery.json", "w") as handle:
    json.dump(results, handle, indent=2)
print(json.dumps(results, indent=2))
