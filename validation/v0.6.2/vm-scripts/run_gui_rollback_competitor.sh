#!/usr/bin/env bash
# Launch a second GUI in the existing session and review rollback while the
# held GUI owns the shared operation lock.
set -eu

GUI_BIN="${RICEKIT_INTEGRATION_GUI:-/home/tester/ricekit-validation/bin/integration/ricekit}"
A11Y="${RICEKIT_A11Y_HELPER:-/home/tester/ricekit-validation/scripts/a11y_reacquire.py}"

dbus="${RICEKIT_SESSION_BUS:-unix:path=/run/user/1000/bus}"
sig="$(ls /run/user/1000/hypr | head -1)"
for pid in $(pgrep -f "^$GUI_BIN-rollback$" || true); do
    kill "$pid" 2>/dev/null || true
done
sleep 1
sed -i 's/^startup_page = .*/startup_page = "overview"/' /home/tester/.config/ricekit/gui-prefs.toml
COMPETITOR_BIN="${RICEKIT_INTEGRATION_GUI_COMPETITOR:-${GUI_BIN}-rollback}"
su - tester -c "DBUS_SESSION_BUS_ADDRESS=$dbus XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 GDK_BACKEND=wayland HYPRLAND_INSTANCE_SIGNATURE=$sig GTK_A11Y=atspi $COMPETITOR_BIN </dev/null >/tmp/ricekit-rollback-competitor.log 2>&1 &"

result=1
for _ in $(seq 1 20); do
    if su - tester -c "DBUS_SESSION_BUS_ADDRESS=$dbus AT_SPI_BUS_ADDRESS=${RICEKIT_AT_SPI_BUS:-unix:path=/run/user/1000/at-spi/bus} XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 timeout 120 python3 $A11Y $(basename "$COMPETITOR_BIN") rollback_start" >/tmp/ricekit-rollback-a11y.log 2>&1; then
        result=0
        break
    fi
    sleep 0.5
done
sleep 2
exit "$result"
