#!/usr/bin/env bash
# Start a validation GUI on the existing tester Wayland/AT-SPI session.
set -eu

BIN="${1:?GUI binary is required}"
EXTRA_ENV="${2:-}"
PAGE="${3:-library}"
PREFS=/home/tester/.config/ricekit/gui-prefs.toml
DBUS="${RICEKIT_SESSION_BUS:-unix:path=/run/user/1000/bus}"
AT_SPI="${RICEKIT_AT_SPI_BUS:-unix:path=/run/user/1000/at-spi/bus}"
READY="${RICEKIT_A11Y_READY:-/home/tester/ricekit-validation/scripts/a11y_ready.py}"

if [ -f "$PREFS" ]; then
    sed -i "s/^startup_page = .*/startup_page = \"$PAGE\"/" "$PREFS"
    chown tester:tester "$PREFS"
fi

for pid in $(pgrep -fx "$BIN" || true); do
    kill "$pid" 2>/dev/null || true
done
sleep 1
su - tester -c "XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 DBUS_SESSION_BUS_ADDRESS=$DBUS AT_SPI_BUS_ADDRESS=$AT_SPI GTK_A11Y=atspi $EXTRA_ENV $BIN </dev/null >/tmp/ricekit-gui.log 2>&1 &"
pid=""
for _ in $(seq 1 40); do
    pid="$(pgrep -fx "$BIN" | head -1 || true)"
    [ -n "$pid" ] && break
    sleep 0.25
done
[ -n "$pid" ] || { echo "GUI process did not start: $BIN" >&2; exit 1; }
if ! su - tester -c "DBUS_SESSION_BUS_ADDRESS=$DBUS AT_SPI_BUS_ADDRESS=$AT_SPI XDG_RUNTIME_DIR=/run/user/1000 timeout 25 python3 $READY ricekit 20 $pid"; then
    echo "AT-SPI readiness failed for pid=$pid" >&2
    tail -80 /tmp/ricekit-gui.log >&2 || true
    exit 1
fi
echo "GUI_READY pid=$pid bin=$BIN dbus=$DBUS at_spi=$AT_SPI"
