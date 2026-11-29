#!/usr/bin/env python3
"""REMOTE-027: concurrent remote operations on one local XDG sandbox."""

import json, os, shutil, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.3.0"
REPO = "/home/Isaac/ricekit/examples/remote-repository"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
BASE = f"{ROOT}/concurrent"
PORT = 8768

shutil.rmtree(BASE, ignore_errors=True)
for sub in ["home", "emptybin"]:
    os.makedirs(f"{BASE}/{sub}", exist_ok=True)
env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
           XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
           XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache",
           RICEKIT_TEST_ALLOW_HTTP="1")

def run(*args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

server = subprocess.Popen(["python3", "-m", "http.server", str(PORT), "--bind", "127.0.0.1"],
                          cwd=REPO, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(0.4)
url = f"http://127.0.0.1:{PORT}/index.toml"
run("repo", "add", "demo", url)
run("trust", "add", "demo", f"{REPO}/test-key.pub", inp="y\n")

results = {}
# Same repository synchronized by four processes.
procs = [subprocess.Popen([BIN, "repo", "sync", "demo"], env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) for _ in range(4)]
for p in procs: p.communicate(timeout=60)
results["sync_same_repo"] = [p.returncode for p in procs]

# Different packages downloaded concurrently.
targets = ["demo/tokyo-night@1.0.0", "demo/nord-frost", "demo/gruvbox", "demo/tokyo-night@1.1.0"]
procs = [subprocess.Popen([BIN, "download", target], env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) for target in targets]
for p in procs: p.communicate(timeout=120)
results["download_different"] = [p.returncode for p in procs]

# Same package downloaded by four processes.
procs = [subprocess.Popen([BIN, "download", "demo/tokyo-night@1.0.0"], env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) for _ in range(4)]
for p in procs: p.communicate(timeout=120)
results["download_same"] = [p.returncode for p in procs]

registry = open(f"{BASE}/state/ricekit/library.toml").read()
results["duplicate_registrations"] = max(0, registry.count('id = "tokyo-night"') - 1)
results["library_check"] = run("library", "check").returncode
results["pending"] = "No transactions require recovery" in run("recover").stdout
server.terminate(); server.wait(timeout=10)

with open(f"{ROOT}/concurrency-results.json", "w") as f:
    json.dump(results, f, indent=2)
print(json.dumps(results, indent=2))
