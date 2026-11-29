#!/usr/bin/env python3
"""Scripted GUI checks under Xvfb (not a Wayland integration test)."""

import json, os, shutil, subprocess, time

ROOT = "/home/Isaac/ricekit"
BIN = f"{ROOT}/target/debug/ricectl"
GUI = f"{ROOT}/target/release/ricekit"
REPO = f"{ROOT}/examples/remote-repository"
BASE = f"{ROOT}/validation/v0.6.1/gui-env"
OUT = f"{ROOT}/validation/v0.6.1/screenshots"
PORT = 8791

shutil.rmtree(BASE, ignore_errors=True)
shutil.rmtree(OUT, ignore_errors=True)
for sub in ["home", "emptybin", "runtime"]:
    os.makedirs(f"{BASE}/{sub}", exist_ok=True)
os.makedirs(OUT, exist_ok=True)
env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
           XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
           XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache",
           XDG_RUNTIME_DIR=f"{BASE}/runtime", RICEKIT_TEST_ALLOW_HTTP="1")

def run(*args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

results = {}
# Populate library from local examples.
for example in ["tokyo-night", "nord-frost"]:
    p = run("import", f"{ROOT}/examples/{example}")
    results[f"import_{example}"] = p.returncode == 0

# Seed a trusted remote catalog so Discover is functional.
server = subprocess.Popen(["python3", "-m", "http.server", str(PORT), "--bind", "127.0.0.1"],
                          cwd=REPO, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(0.4)
url = f"http://127.0.0.1:{PORT}/index.toml"
run("repo", "add", "demo", url)
run("trust", "add", "demo", f"{REPO}/test-key.pub", inp="y\n")
sync = run("repo", "sync", "demo")
results["catalog_sync"] = "VERIFIED" in sync.stdout
server.terminate(); server.wait(timeout=10)

def launch(page, shot, theme="dark"):
    prefs = f'startup_page = "{page}"\nwidth = 1100\nheight = 760\nrestore_window_size = true\ntheme = "{theme}"\nreduced_motion = false\npreview_density = false\n'
    open(f"{BASE}/config/ricekit/gui-prefs.toml", "w").write(prefs)
    script = '''
export GDK_BACKEND=x11
export HOME="$1/home" XDG_CONFIG_HOME="$1/config" XDG_DATA_HOME="$1/data" \\
       XDG_STATE_HOME="$1/state" XDG_CACHE_HOME="$1/cache" XDG_RUNTIME_DIR="$1/runtime"
"$2/target/release/ricekit" > "$1/gui-$3.log" 2>&1 &
PID=$!
S=$(date +%s%N)
for i in $(seq 1 100); do
  if xdotool search --name RiceKit >/dev/null 2>&1; then
    E=$(date +%s%N); echo $(( (E-S)/1000000 )); break
  fi
  sleep 0.02
done
sleep 3
import -window root "$4/$3.png" 2>/dev/null || true
xdotool key --clearmodifiers ctrl+q 2>/dev/null || true
sleep 1
if kill -0 $PID 2>/dev/null; then
  xdotool key --clearmodifiers ctrl+q 2>/dev/null || true
  sleep 1
fi
if kill -0 $PID 2>/dev/null; then echo "STILL_RUNNING"; kill $PID; else echo "QUIT_OK"; fi
wait $PID 2>/dev/null || true
'''
    p = subprocess.run(["xvfb-run", "-a", "-s", "-screen 0 1280x900x24", "bash", "-c", script,
                        "_", BASE, ROOT, shot, OUT], capture_output=True, text=True, timeout=60)
    lines = [line for line in p.stdout.strip().splitlines() if line]
    return lines[-1] if lines else "", lines[0] if lines else ""

for page in ["overview", "library", "discover", "rotation", "dependencies",
             "repositories", "trust", "history", "backups", "diagnostics", "settings"]:
    quit_state, visible_ms = launch(page, page)
    results[page] = {"visible_ms": visible_ms, "quit": quit_state,
                     "screenshot": os.path.exists(f"{OUT}/{page}.png")}

# Light appearance screenshot.
results["overview_light"] = launch("overview", "overview-light", theme="light")

results["ctrl_q_quit"] = all(results[p]["quit"] == "QUIT_OK" for p in results if isinstance(results[p], dict))
open(f"{ROOT}/validation/v0.6.1/launch-results.json", "w").write(json.dumps(results, indent=2))
print(json.dumps(results, indent=2))
