#!/usr/bin/env python3
"""REMOTE-026/043: real SIGKILL interruptions in remote operations."""

import json, os, shutil, signal, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.3.0"
REPO = "/home/Isaac/ricekit/examples/remote-repository"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
PORT = 8767
URL = f"http://127.0.0.1:{PORT}/index.toml"

def sandbox(name):
    base = f"{ROOT}/interrupt-{name}"
    shutil.rmtree(base, ignore_errors=True)
    for sub in ["home", "emptybin"]:
        os.makedirs(f"{base}/{sub}", exist_ok=True)
    env = dict(PATH=f"{base}/emptybin", HOME=f"{base}/home",
               XDG_CONFIG_HOME=f"{base}/config", XDG_DATA_HOME=f"{base}/data",
               XDG_STATE_HOME=f"{base}/state", XDG_CACHE_HOME=f"{base}/cache",
               RICEKIT_TEST_ALLOW_HTTP="1")
    return base, env

def run(env, *args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

def prepare(env, base):
    run(env, "repo", "add", "demo", URL)
    run(env, "trust", "add", "demo", f"{REPO}/test-key.pub", inp="y\n")

def kill_at(env, base, hook, args, inp=None):
    marker = f"{base}/{hook}.marker"
    child = subprocess.Popen([BIN, *args], env=dict(env, RICEKIT_TEST_HOOK=hook, RICEKIT_TEST_HOOK_FILE=marker),
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    if inp:
        child.stdin.write(inp); child.stdin.close()
    deadline = time.time() + 10
    while not os.path.exists(marker) and time.time() < deadline:
        time.sleep(0.002)
    reached = os.path.exists(marker)
    if reached:
        open(marker + ".release", "w").write("go")
    child.send_signal(signal.SIGKILL)
    child.wait(timeout=30)
    return reached, child.returncode

results = {}
server = subprocess.Popen(["python3", "-m", "http.server", str(PORT), "--bind", "127.0.0.1"],
                          cwd=REPO, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(0.4)

# Sync interruption at catalog publication, after a first valid sync.
base, env = sandbox("sync-publish")
prepare(env, base)
run(env, "repo", "sync", "demo")
reached, exit_code = kill_at(env, base, "catalog_publishing", ["repo", "sync", "demo"])
recover = run(env, "recover")
results["sync_publishing"] = {
    "hook_reached": reached, "exit": exit_code,
    "recover_exit": recover.returncode,
    "catalog_preserved": "tokyo-night" in run(env, "search", "tokyo", "--remote").stdout,
    "pending_after": "No transactions require recovery" in run(env, "recover").stdout,
}

# Download interruptions at each remote phase.
for hook in ["package_downloaded", "package_verified", "extracting", "importing", "provenance_write"]:
    base, env = sandbox(hook)
    prepare(env, base)
    run(env, "repo", "sync", "demo")
    reached, exit_code = kill_at(env, base, hook, ["download", "demo/tokyo-night@1.0.0"])
    recover = run(env, "recover")
    list_output = run(env, "list").stdout
    results[hook] = {
        "hook_reached": reached,
        "exit": exit_code,
        "recover_exit": recover.returncode,
        "no_partial_package": "tokyo-night" not in list_output or hook == "provenance_write",
        "pending_after": "No transactions require recovery" in run(env, "recover").stdout,
    }

server.terminate(); server.wait(timeout=10)
with open(f"{ROOT}/download-recovery.json", "w") as f:
    json.dump(results, f, indent=2)
print(json.dumps(results, indent=2))
