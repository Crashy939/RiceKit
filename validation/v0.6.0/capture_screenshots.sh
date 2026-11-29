#!/usr/bin/env bash
set -u
ROOT=/home/Isaac/ricekit
OUT=$ROOT/validation/v0.6.0/screenshots
ENV=$ROOT/validation/v0.6.0/gui-env
rm -rf "$OUT" "$ENV"
mkdir -p "$OUT" "$ENV/home" "$ENV/emptybin" "$ENV/config/ricekit"
export HOME=$ENV/home XDG_CONFIG_HOME=$ENV/config XDG_DATA_HOME=$ENV/data \
       XDG_STATE_HOME=$ENV/state XDG_CACHE_HOME=$ENV/cache
$ROOT/target/debug/ricectl import $ROOT/examples/tokyo-night >/dev/null 2>&1 || true
$ROOT/target/debug/ricectl import $ROOT/examples/nord-frost >/dev/null 2>&1 || true
printf 'schema_version = 1\n[dependencies]\nprivileged_installation = false\n' > "$ENV/config/ricekit/config.toml"

xvfb-run -a -s "-screen 0 1280x900x24" bash -c '
  export GDK_BACKEND=x11
  export HOME="$1/home" XDG_CONFIG_HOME="$1/config" XDG_DATA_HOME="$1/data" \
         XDG_STATE_HOME="$1/state" XDG_CACHE_HOME="$1/cache"
  "$2/target/release/ricekit" > "$1/gui.log" 2>&1 &
  PID=$!
  sleep 3
  import -window root "$3/overview.png" 2>/dev/null || true
  capture() { xdotool mousemove 95 "$1" click 1 2>/dev/null || true; sleep 1; import -window root "$3/$2.png" 2>/dev/null || true; }
  capture 58 library
  capture 101 discover
  capture 137 rotation
  capture 174 dependencies
  capture 214 repositories
  capture 253 history
  capture 290 backups
  capture 328 diagnostics
  capture 365 settings
  kill "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true
' _ "$ENV" "$ROOT" "$OUT"

# Light appearance screenshot from an explicit GUI preference.
printf 'startup_page = "overview"\nwidth = 1100\nheight = 760\nrestore_window_size = true\ntheme = "light"\nreduced_motion = false\npreview_density = false\n' > "$ENV/config/ricekit/gui-prefs.toml"
xvfb-run -a -s "-screen 0 1280x900x24" bash -c '
  export GDK_BACKEND=x11
  export HOME="$1/home" XDG_CONFIG_HOME="$1/config" XDG_DATA_HOME="$1/data" \
         XDG_STATE_HOME="$1/state" XDG_CACHE_HOME="$1/cache"
  "$2/target/release/ricekit" > "$1/gui-light.log" 2>&1 &
  PID=$!
  sleep 3
  import -window root "$3/overview-light.png" 2>/dev/null || true
  kill "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true
' _ "$ENV" "$ROOT" "$OUT"
ls -1 "$OUT"
