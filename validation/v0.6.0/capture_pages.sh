#!/usr/bin/env bash
set -u
ROOT=/home/Isaac/ricekit
OUT=$ROOT/validation/v0.6.0/screenshots
ENV=$ROOT/validation/v0.6.0/gui-env
mkdir -p "$OUT"
for page in library discover rotation dependencies repositories history backups diagnostics settings; do
  printf 'startup_page = "%s"\nwidth = 1100\nheight = 760\nrestore_window_size = true\ntheme = "dark"\nreduced_motion = false\npreview_density = false\n' "$page" > "$ENV/config/ricekit/gui-prefs.toml"
  xvfb-run -a -s "-screen 0 1280x900x24" bash -c '
    export GDK_BACKEND=x11
    export HOME="$1/home" XDG_CONFIG_HOME="$1/config" XDG_DATA_HOME="$1/data" \
           XDG_STATE_HOME="$1/state" XDG_CACHE_HOME="$1/cache"
    "$2/target/release/ricekit" > "$1/gui-$3.log" 2>&1 &
    PID=$!
    sleep 2
    import -window root "$4/$3.png" 2>/dev/null || true
    kill "$PID" 2>/dev/null || true
    wait "$PID" 2>/dev/null || true
  ' _ "$ENV" "$ROOT" "$page" "$OUT"
done
ls -1 "$OUT"
