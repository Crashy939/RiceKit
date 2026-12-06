#!/usr/bin/env python3
"""Reproducible validation scenarios for RiceKit v0.1.2 (VERIFY-016)."""

import hashlib, json, os, shutil, signal, statistics, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.1.2"
DEBUG = "/home/Isaac/ricekit/target/debug/ricectl"
RELEASE = "/home/Isaac/ricekit/target/release/ricectl"
SANDBOXES = f"{ROOT}/sandboxes"

def fresh(name, binary=DEBUG):
    base = f"{SANDBOXES}/{name}"
    shutil.rmtree(base, ignore_errors=True)
    os.makedirs(f"{base}/home", exist_ok=True)
    os.makedirs(f"{base}/emptybin", exist_ok=True)
    env = dict(PATH=f"{base}/emptybin", HOME=f"{base}/home",
               XDG_CONFIG_HOME=f"{base}/config", XDG_DATA_HOME=f"{base}/data",
               XDG_STATE_HOME=f"{base}/state", XDG_CACHE_HOME=f"{base}/cache")
    return base, env, binary

def run(env, binary, *args, input=None):
    return subprocess.run([binary, *args], env=env, input=input, text=True,
                          capture_output=True, timeout=120)

def rice(base, id, files, components=()):
    d = f"{base}/{id}"
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    txt = f'''schema_version = 1
[rice]
id = "{id}"
name = "{id}"
version = "1.0.0"
author = "QA"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[dependencies]
[components]
'''
    for slot, name in components:
        txt += f'{slot} = "{name}"\n'
    for target, content in files.items():
        src = f"{d}/dotfiles/{target}"
        os.makedirs(os.path.dirname(src), exist_ok=True)
        open(src, "w").write(content)
        txt += f'\n[[dotfiles]]\nsource = "dotfiles/{target}"\ntarget = "{target}"\n'
    open(f"{d}/rice.toml", "w").write(txt)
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

results = {}

# Scenario 1: 50 complete rice-switch cycles, isolated from other scenarios.
base, env, binary = fresh("switch-cycles")
a = rice(base, "rice-a", {"hypr/hyprland.conf": "a\n", "waybar/config": "a\n", "rofi/config.rasi": "a\n"},
         [("bar", "waybar"), ("launcher", "rofi")])
b = rice(base, "rice-b", {"hypr/hyprland.conf": "b\n", "waybar/config": "b\n", "rofi/config.rasi": "b\n", "cava/config": "b\n"},
         [("bar", "waybar"), ("launcher", "rofi"), ("visualizer", "cava")])
c = rice(base, "rice-c", {"hypr/hyprland.conf": "c\n"}, [])
os.makedirs(f"{base}/config/hypr", exist_ok=True)
open(f"{base}/config/hypr/hyprland.conf", "w").write("original\n")
initial = tree_hash(f"{base}/config")
switches = rollbacks = mismatches = 0
for _ in range(50):
    for r in (a, b, c):
        p = run(env, binary, "apply", r, "--yes")
        if p.returncode != 0: raise RuntimeError(p.stderr)
        switches += 1
    for _ in range(3):
        p = run(env, binary, "rollback")
        if p.returncode != 0: raise RuntimeError(p.stderr)
        rollbacks += 1
    if tree_hash(f"{base}/config") != initial: mismatches += 1
results["switch_cycles"] = {"cycles": 50, "applies": switches, "rollbacks": rollbacks,
                            "hash_mismatches": mismatches, "final_hash_matches": tree_hash(f"{base}/config") == initial}

# Scenario 2: 100 concurrency cycles with 8 processes.
base, env, binary = fresh("concurrency")
r = rice(base, "concurrent", {"hypr/hyprland.conf": "applied\n"}, [])
ok = blocked = 0
for _ in range(100):
    procs = [subprocess.Popen([binary, "apply", r, "--yes"], env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) for _ in range(8)]
    for p in procs:
        p.communicate(timeout=60)
        if p.returncode == 0: ok += 1
        else: blocked += 1
backups = os.listdir(f"{base}/data/ricekit/backups")
txs = os.listdir(f"{base}/state/ricekit/transactions")
results["concurrency"] = {"cycles": 100, "processes_per_cycle": 8, "successes": ok,
                          "blocked": blocked, "backups": len(backups), "transactions": len(txs),
                          "duplicate_ids": len(backups) != len(set(backups)) or len(txs) != len(set(txs))}

# Scenario 3: 20 cancellations.
base, env, binary = fresh("cancellations")
r = rice(base, "cancel", {"hypr/hyprland.conf": "applied\n"}, [])
cancelled = 0
for _ in range(20):
    p = run(env, binary, "apply", r, input="n\n")
    if p.returncode == 1 and "cancelled" in p.stderr: cancelled += 1
results["cancellations"] = {"executed": 20, "cancelled": cancelled,
                            "backups": len(os.listdir(f"{base}/data/ricekit/backups")) if os.path.isdir(f"{base}/data/ricekit/backups") else 0}

# Scenario 4: real signals at an instrumented phase, each with a fresh sandbox.
signals_result = {}
for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGKILL):
    base, env, binary = fresh(f"signal-{sig.name}")
    r = rice(base, "signal-rice", {"hypr/hyprland.conf": "applied\n"}, [])
    os.makedirs(f"{base}/config/hypr", exist_ok=True)
    open(f"{base}/config/hypr/hyprland.conf", "w").write("original\n")
    initial = tree_hash(f"{base}/config")
    marker = f"{base}/hook.marker"
    child = subprocess.Popen([binary, "apply", r, "--yes"], env=dict(env, RICEKIT_TEST_HOOK="before_commit", RICEKIT_TEST_HOOK_FILE=marker),
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    deadline = time.time() + 10
    while not os.path.exists(marker) and time.time() < deadline: time.sleep(0.002)
    reached = os.path.exists(marker)
    if reached:
        open(marker + ".release", "w").write("go")
        child.send_signal(sig)
    child.communicate(timeout=60)
    dry = run(env, binary, "recover", "--dry-run").stdout
    rec = run(env, binary, "recover")
    signals_result[sig.name] = {"hook_reached": reached, "exit": child.returncode,
                                "pending_detected": "Recovery plan:" in dry,
                                "recover_exit": rec.returncode,
                                "content_restored": tree_hash(f"{base}/config") == initial}
results["real_signals"] = signals_result

# Performance with the release binary (same environment, median of 5).
base, env, binary = fresh("performance", RELEASE)
r1 = rice(base, "perf-1", {"hypr/hyprland.conf": "x\n"}, [])
r1000 = rice(base, "perf-1000", {f"hypr/f{i:04d}.conf": f"{i}\n" for i in range(1000)}, [])
r10000 = rice(base, "perf-10000", {f"hypr/f{i:05d}.conf": f"{i}\n" for i in range(10000)}, [])
def measure(args, n=5):
    times = []
    for _ in range(n):
        s = time.perf_counter(); run(env, binary, *args); times.append((time.perf_counter()-s)*1000)
    return {"median_ms": round(statistics.median(times), 2), "min_ms": round(min(times), 2), "max_ms": round(max(times), 2)}
perf = {"startup": measure(["--version"]), "validate": measure(["validate", r1]),
        "dry_run": measure(["apply", r1, "--dry-run"]), "apply_1_file": measure(["apply", r1, "--yes"]),
        "apply_1000_files": measure(["apply", r1000, "--yes"], 1),
        "apply_10000_files": measure(["apply", r10000, "--yes"], 1),
        "rollback": measure(["rollback"], 3), "recover": measure(["recover"], 3),
        "binary_size_bytes": os.path.getsize(RELEASE)}
real_env = dict(os.environ, XDG_CONFIG_HOME=f"{base}/doc-config", XDG_DATA_HOME=f"{base}/doc-data",
                XDG_STATE_HOME=f"{base}/doc-state", XDG_CACHE_HOME=f"{base}/doc-cache")
times = []
for _ in range(5):
    s = time.perf_counter(); subprocess.run([RELEASE, "doctor"], env=real_env, capture_output=True); times.append((time.perf_counter()-s)*1000)
perf["doctor_real_pacman"] = {"median_ms": round(statistics.median(times), 2), "min_ms": round(min(times), 2), "max_ms": round(max(times), 2)}
results["performance"] = perf

os.makedirs(ROOT, exist_ok=True)
open(f"{ROOT}/concurrency-results.json", "w").write(json.dumps(results["concurrency"], indent=2))
open(f"{ROOT}/transaction-recovery.json", "w").write(json.dumps(results["real_signals"], indent=2))
open(f"{ROOT}/performance.json", "w").write(json.dumps(perf, indent=2))
open(f"{ROOT}/functional-tests.json", "w").write(json.dumps({k: v for k, v in results.items() if k != "performance"}, indent=2))
print(json.dumps(results, indent=2))
