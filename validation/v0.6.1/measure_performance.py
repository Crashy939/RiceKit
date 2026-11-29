#!/usr/bin/env python3
"""Measure release performance in an isolated Xvfb session.

These numbers describe an Xvfb/X11 display, not a real Wayland desktop.
"""

import json, os, shutil, statistics, subprocess, time

ROOT = "/home/Isaac/ricekit"
BASE = f"{ROOT}/validation/v0.6.1/perf-env"
OUT = f"{ROOT}/validation/v0.6.1"

shutil.rmtree(BASE, ignore_errors=True)
for sub in ["home", "emptybin", "runtime"]:
    os.makedirs(f"{BASE}/{sub}", exist_ok=True)

# Populate a library with the two example rices.
env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
           XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
           XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache",
           XDG_RUNTIME_DIR=f"{BASE}/runtime")
for example in ["tokyo-night", "nord-frost"]:
    subprocess.run([f"{ROOT}/target/release/ricectl", "import", f"{ROOT}/examples/{example}"],
                   env=env, capture_output=True, timeout=60)

# CLI startup: 40 invocations of --version.
cli_times = []
for _ in range(40):
    start = time.perf_counter_ns()
    subprocess.run([f"{ROOT}/target/release/ricectl", "--version"],
                   env=env, capture_output=True, timeout=10)
    cli_times.append((time.perf_counter_ns() - start) / 1_000_000)

# GUI: launch under Xvfb, sample /proc while running, drive 100 page switches.
script = r'''
export GDK_BACKEND=x11
export HOME="$1/home" XDG_CONFIG_HOME="$1/config" XDG_DATA_HOME="$1/data" \
       XDG_STATE_HOME="$1/state" XDG_CACHE_HOME="$1/cache" XDG_RUNTIME_DIR="$1/runtime"
printf 'startup_page = "overview"\nwidth = 1100\nheight = 760\nrestore_window_size = true\ntheme = "dark"\nreduced_motion = false\npreview_density = false\n' > "$1/config/ricekit/gui-prefs.toml"
"$2/target/release/ricekit" > "$1/gui.log" 2>&1 &
PID=$!
S=$(date +%s%N)
for i in $(seq 1 200); do
  if xdotool search --name RiceKit >/dev/null 2>&1; then E=$(date +%s%N); echo "VISIBLE $(( (E-S)/1000000 ))"; break; fi
  sleep 0.01
done
sleep 2
echo "PID $PID"
# Idle sample: RSS, PSS, HWM, and CPU ticks.
read RU RSS SHM TEXT DATA SWAP < <(awk '/VmRSS|VmPTE/ {print $2}' /proc/$PID/status | tr '\n' ' ')
echo "RSS $RSS"
PSS=$(awk '/Pss:/ {print $2; exit}' /proc/$PID/smaps_rollup 2>/dev/null || echo 0)
echo "PSS $PSS"
HWM=$(awk '/VmHWM:/ {print $2}' /proc/$PID/status)
echo "HWM $HWM"
CPU1=$(awk '{print $14+$15}' /proc/$PID/stat)
sleep 3
CPU2=$(awk '{print $14+$15}' /proc/$PID/stat)
echo "CPU_DELTA $((CPU2-CPU1))"
# Warm restart: quit and relaunch, measure again.
kill $PID; wait $PID 2>/dev/null
S=$(date +%s%N)
"$2/target/release/ricekit" > "$1/gui2.log" 2>&1 &
PID=$!
for i in $(seq 1 200); do
  if xdotool search --name RiceKit >/dev/null 2>&1; then E=$(date +%s%N); echo "WARM $(( (E-S)/1000000 ))"; break; fi
  sleep 0.01
done
sleep 1
RSS1=$(awk '/VmRSS:/ {print $2}' /proc/$PID/status)
# 100 repeated page switches via sidebar clicks.
for n in $(seq 1 100); do
  xdotool mousemove 95 105 click 1 2>/dev/null
  xdotool mousemove 95 290 click 1 2>/dev/null
done
sleep 2
RSS2=$(awk '/VmRSS:/ {print $2}' /proc/$PID/status)
echo "NAV_RSS $RSS1 $RSS2"
kill $PID 2>/dev/null; wait $PID 2>/dev/null || true
'''
p = subprocess.run(["xvfb-run", "-a", "-s", "-screen 0 1280x900x24", "bash", "-c", script,
                    "_", BASE, ROOT], capture_output=True, text=True, timeout=120)
metrics = {}
for line in p.stdout.splitlines():
    parts = line.split()
    if len(parts) == 2 and parts[0] in ("VISIBLE", "WARM", "PID", "RSS", "PSS", "HWM", "CPU_DELTA"):
        metrics[parts[0]] = int(parts[1])
    elif line.startswith("NAV_RSS"):
        _, a, b = line.split()
        metrics["NAV_RSS"] = [int(a), int(b)]

result = {
    "cli_binary_bytes": os.path.getsize(f"{ROOT}/target/release/ricectl"),
    "gui_binary_bytes": os.path.getsize(f"{ROOT}/target/release/ricekit"),
    "cli_startup_ms": {
        "samples": len(cli_times),
        "median": round(statistics.median(cli_times), 2),
        "min": round(min(cli_times), 2),
        "max": round(max(cli_times), 2),
    },
    "gui_time_to_visible_ms_xvfb": metrics.get("VISIBLE"),
    "gui_warm_start_ms_xvfb": metrics.get("WARM"),
    "idle_rss_kb_xvfb": metrics.get("RSS"),
    "idle_pss_kb_xvfb": metrics.get("PSS"),
    "peak_rss_hwm_kb_xvfb": metrics.get("HWM"),
    "idle_cpu_ticks_over_3s": metrics.get("CPU_DELTA"),
    "rss_before_after_100_navigations_kb": metrics.get("NAV_RSS"),
    "thumbnail_memory_cache": "not implemented (previews loaded lazily, no cache)",
    "thumbnail_disk_cache": "not implemented",
    "search_1000_rices": "not measured (no GUI virtualized list for synthetic 1000 entries)",
    "note": "All GUI figures are from Xvfb/X11, not a real Wayland desktop.",
}
open(f"{OUT}/performance.json", "w").write(json.dumps(result, indent=2))
print(json.dumps(result, indent=2))
