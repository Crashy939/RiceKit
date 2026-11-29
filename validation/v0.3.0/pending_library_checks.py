#!/usr/bin/env python3
"""PRE-002: close pending local-library verifications before remote work."""

import json, os, shutil, signal, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.3.0"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"

def fresh(name):
    base = f"{ROOT}/{name}"
    shutil.rmtree(base, ignore_errors=True)
    os.makedirs(f"{base}/home", exist_ok=True)
    os.makedirs(f"{base}/emptybin", exist_ok=True)
    env = dict(PATH=f"{base}/emptybin", HOME=f"{base}/home",
               XDG_CONFIG_HOME=f"{base}/config", XDG_DATA_HOME=f"{base}/data",
               XDG_STATE_HOME=f"{base}/state", XDG_CACHE_HOME=f"{base}/cache")
    return base, env

def run(env, *args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

def rice(base, id, version="1.0.0", content="a"):
    d = f"{base}/src-{id}-{version}"
    os.makedirs(f"{d}/dotfiles/hypr", exist_ok=True)
    open(f"{d}/rice.toml", "w").write(f'''schema_version = 1
[rice]
id = "{id}"
name = "{id}"
version = "{version}"
author = "QA"
description = "Synthetic pending-test rice"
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
    open(f"{d}/dotfiles/hypr/hyprland.conf", "w").write(f"{content}\n")
    return d

results = {}

# 1. random followed by a real apply in an isolated XDG sandbox.
base, env = fresh("random-apply")
src = rice(base, "random-rice")
assert run(env, "import", src).returncode == 0
p = run(env, "random", inp="y\n")
results["random_apply"] = {"exit": p.returncode, "active": "random-rice" in run(env, "status").stdout,
                           "selected": "Selected:" in p.stdout}

# 2. interrupted removal and recovery.
base, env = fresh("remove-interrupt")
src = rice(base, "remove-rice")
assert run(env, "import", src).returncode == 0
marker = f"{base}/m"
child = subprocess.Popen([BIN, "remove", "remove-rice"], env=dict(env, RICEKIT_TEST_HOOK="library_removing", RICEKIT_TEST_HOOK_FILE=marker),
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
child.stdin.write("y\n"); child.stdin.close()
deadline = time.time() + 10
while not os.path.exists(marker) and time.time() < deadline: time.sleep(0.002)
reached = os.path.exists(marker)
if reached: open(marker + ".release", "w").write("go")
child.send_signal(signal.SIGKILL); child.wait(timeout=30)
rec1 = run(env, "recover"); rec2 = run(env, "recover")
check = run(env, "library", "check")
results["interrupted_removal"] = {"hook_reached": reached, "exit": child.returncode,
                                   "recover_exit": rec1.returncode,
                                   "idempotent": "No transactions require recovery" in rec2.stdout,
                                   "package_valid": "ricekit-integrity.toml" in os.listdir(f"{base}/data/ricekit/library/rices/remove-rice/1.0.0") if os.path.isdir(f"{base}/data/ricekit/library/rices/remove-rice/1.0.0") else False,
                                   "check_exit": check.returncode}

# 3. interrupted repair and recovery.
base, env = fresh("repair-interrupt")
src = rice(base, "repair-rice")
assert run(env, "import", src).returncode == 0
orig = f"{base}/data/ricekit/library/rices/repair-rice/1.0.0"
orphan = f"{base}/data/ricekit/library/rices/orphan-rice/1.0.0"
shutil.copytree(orig, orphan)
marker = f"{base}/m"
child = subprocess.Popen([BIN, "library", "repair"], env=dict(env, RICEKIT_TEST_HOOK="library_repair_write", RICEKIT_TEST_HOOK_FILE=marker),
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
child.stdin.write("y\n"); child.stdin.close()
deadline = time.time() + 10
while not os.path.exists(marker) and time.time() < deadline: time.sleep(0.002)
reached = os.path.exists(marker)
if reached: open(marker + ".release", "w").write("go")
child.send_signal(signal.SIGKILL); child.wait(timeout=30)
run(env, "recover")
results["interrupted_repair"] = {"hook_reached": reached, "exit": child.returncode,
                                 "pending_after_recovery": "No transactions require recovery" in run(env, "recover").stdout}

# 4. concurrent operations that touch the library.
base, env = fresh("concurrent-library")
a = rice(base, "rice-a")
b = rice(base, "rice-b")
assert run(env, "import", a).returncode == 0
assert run(env, "import", b).returncode == 0
pairs = {
    "import_remove": [("import", a), ("remove", "rice-a")],
    "apply_remove": [("apply", "rice-a", "--yes"), ("remove", "rice-a")],
    "verify_remove": [("verify", "--all"), ("remove", "rice-b")],
    "repair_import": [("library", "repair"), ("import", b)],
}
outcomes = {}
for name, ops in pairs.items():
    procs = [subprocess.Popen([BIN, *op], env=env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) for op in ops]
    for p in procs:
        try: p.stdin.write("y\n"); p.stdin.close()
        except BrokenPipeError: pass
        p.communicate(timeout=60)
    outcomes[name] = [p.returncode for p in procs]
results["concurrent_operations"] = outcomes

# 5. shared library from different state directories.
base, env = fresh("shared-state")
src = rice(base, "shared-rice")
env_a = dict(env, XDG_STATE_HOME=f"{base}/state-a")
env_b = dict(env, XDG_STATE_HOME=f"{base}/state-b")
p1 = subprocess.Popen([BIN, "import", src], env=env_a, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
p2 = subprocess.Popen([BIN, "import", src], env=env_b, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
o1, e1 = p1.communicate(timeout=60); o2, e2 = p2.communicate(timeout=60)
results["shared_library_different_state"] = {"exits": [p1.returncode, p2.returncode],
                                             "one_busy": "already in progress" in e1 + e2,
                                             "packages": len(os.listdir(f"{base}/data/ricekit/library/rices/shared-rice"))}

os.makedirs(ROOT, exist_ok=True)
with open(f"{ROOT}/pending-library-tests.json", "w") as f:
    json.dump(results, f, indent=2)
print(json.dumps(results, indent=2))
