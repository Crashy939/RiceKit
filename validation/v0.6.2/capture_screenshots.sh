#!/usr/bin/env bash
set -u
ROOT=/home/Isaac/ricekit
OUT=$ROOT/validation/v0.6.2/screenshots
ENV=$ROOT/validation/v0.6.2/gui-env
rm -rf "$OUT" "$ENV"
mkdir -p "$OUT" "$ENV/home" "$ENV/emptybin" "$ENV/runtime" "$ENV/config/ricekit"
export HOME=$ENV/home XDG_CONFIG_HOME=$ENV/config XDG_DATA_HOME=$ENV/data \
       XDG_STATE_HOME=$ENV/state XDG_CACHE_HOME=$ENV/cache
$ROOT/target/release/ricectl import $ROOT/examples/tokyo-night >/dev/null 2>&1 || true
$ROOT/target/release/ricectl import $ROOT/examples/nord-frost >/dev/null 2>&1 || true
for page in overview library discover settings; do
  printf 'startup_page = "%s"\nwidth = 1100\nheight = 760\nrestore_window_size = true\ntheme = "dark"\nreduced_motion = false\npreview_density = false\n' "$page" > "$ENV/config/ricekit/gui-prefs.toml"
  xvfb-run -a -s "-screen 0 1280x900x24" bash -c '
    export GDK_BACKEND=x11
    export HOME="$1/home" XDG_CONFIG_HOME="$1/config" XDG_DATA_HOME="$1/data" \
           XDG_STATE_HOME="$1/state" XDG_CACHE_HOME="$1/cache" XDG_RUNTIME_DIR="$1/runtime"
    "$2/target/release/ricekit" > "$1/gui-$3.log" 2>&1 &
    PID=$!
    for i in $(seq 1 200); do if xdotool search --name RiceKit >/dev/null 2>&1; then break; fi; sleep 0.02; done
    sleep 3
    import -window root "$4/$3.png" 2>/dev/null || true
    kill $PID 2>/dev/null; wait $PID 2>/dev/null || true
  ' _ "$ENV" "$ROOT" "$page" "$OUT"
done
ls -1 "$OUT"
