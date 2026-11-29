#!/usr/bin/env python3
"""Clean memory/CPU sampling of the release GUI inside an Xvfb shell."""

import json, os, shutil, subprocess

ROOT = "/home/Isaac/ricekit"
BASE = f"{ROOT}/validation/v0.6.1/mem-env"
shutil.rmtree(BASE, ignore_errors=True)
for sub in ["home", "emptybin", "runtime"]:
    os.makedirs(f"{BASE}/{sub}", exist_ok=True)
env = dict(PATH=f"{BASE}/emptybin:/usr/bin:/bin", HOME=f"{BASE}/home",
           XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
           XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache",
           XDG_RUNTIME_DIR=f"{BASE}/runtime")

script = r'''
export GDK_BACKEND=x11
export HOME="$1/home" XDG_CONFIG_HOME="$1/config" XDG_DATA_HOME="$1/data" \
       XDG_STATE_HOME="$1/state" XDG_CACHE_HOME="$1/cache" XDG_RUNTIME_DIR="$1/runtime"
printf 'startup_page = "overview"\nwidth = 1100\nheight = 760\nrestore_window_size = true\ntheme = "dark"\nreduced_motion = false\npreview_density = false\n' > "$1/config/ricekit/gui-prefs.toml"
"$2/target/release/ricekit" > "$1/gui.log" 2>&1 &
PID=$!
for i in $(seq 1 200); do
  if xdotool search --name RiceKit >/dev/null 2>&1; then break; fi
  sleep 0.01
done
sleep 2
sample() {
  echo "RSS $(awk '/^VmRSS:/ {print $2}' /proc/$PID/status)"
  echo "HWM $(awk '/^VmHWM:/ {print $2}' /proc/$PID/status)"
  echo "THREADS $(awk '/^Threads:/ {print $2}' /proc/$PID/status)"
  echo "PSS $(awk '/^Pss:/ {print $2; exit}' /proc/$PID/smaps_rollup 2>/dev/null)"
  echo "CPU $(awk '{print $14+$15}' /proc/$PID/stat)"
}
echo "=== IDLE ==="; sample
sleep 3
echo "=== IDLE2 ==="; sample
for n in $(seq 1 100); do
  xdotool mousemove 95 105 click 1 2>/dev/null
  xdotool mousemove 95 290 click 1 2>/dev/null
done
sleep 2
echo "=== NAV ==="; sample
kill $PID 2>/dev/null; wait $PID 2>/dev/null || true
'''
p = subprocess.run(["xvfb-run", "-a", "-s", "-screen 0 1280x900x24", "bash", "-c", script,
                    "_", BASE, ROOT], capture_output=True, text=True, env=env, timeout=120)
sections = {}
current = None
for line in p.stdout.splitlines():
    if line.startswith("=== "):
        current = line.strip("= ")
        sections[current] = {}
    elif current and " " in line:
        key, value = line.split(" ", 1)
        sections[current][key] = int(value) if value.isdigit() else value

idle, idle2, nav = sections.get("IDLE", {}), sections.get("IDLE2", {}), sections.get("NAV", {})
result = {
    "idle_rss_kb": idle.get("RSS"),
    "idle_pss_kb": idle.get("PSS"),
    "peak_rss_hwm_kb": idle.get("HWM"),
    "threads": idle.get("THREADS"),
    "idle_cpu_ticks_over_3s": idle2.get("CPU", 0) - idle.get("CPU", 0),
    "rss_after_100_navigations_kb": nav.get("RSS"),
    "hwm_after_100_navigations_kb": nav.get("HWM"),
    "pss_after_100_navigations_kb": nav.get("PSS"),
    "environment": "Xvfb/X11 software rendering; navigation driven with xdotool inside the Xvfb shell; not a Wayland measurement",
}
open(f"{ROOT}/validation/v0.6.1/memory.json", "w").write(json.dumps(result, indent=2))
print(json.dumps(result, indent=2))
