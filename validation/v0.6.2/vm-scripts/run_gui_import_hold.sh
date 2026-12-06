#!/usr/bin/env bash
# Start the production GUI local-import workflow and hold its LibraryLock.
set -eu

GUI_BIN="${RICEKIT_INTEGRATION_GUI:-/home/tester/ricekit-validation/bin/integration-debug/ricekit}"
SOURCE="${RICEKIT_IMPORT_SOURCE:?RICEKIT_IMPORT_SOURCE is required}"
MARKER="${RICEKIT_TEST_HOOK_FILE:?RICEKIT_TEST_HOOK_FILE is required}"

bash /home/tester/ricekit-validation/scripts/run_persistent_session.sh \
    "$GUI_BIN" \
    "RICEKIT_TEST_HOOK=${RICEKIT_TEST_HOOK:?RICEKIT_TEST_HOOK is required} RICEKIT_TEST_HOOK_FILE=$MARKER" \
    library >/tmp/ricekit-import-hold-session.log 2>&1
PID="$(pgrep -fx "$GUI_BIN" | head -1)"
DBUS="${RICEKIT_SESSION_BUS:-unix:path=/run/user/1000/bus}"
AT_SPI="${RICEKIT_AT_SPI_BUS:-unix:path=/run/user/1000/at-spi/bus_0}"
su - tester -c "DBUS_SESSION_BUS_ADDRESS=$DBUS AT_SPI_BUS_ADDRESS=$AT_SPI XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 timeout 60 python3 /home/tester/ricekit-validation/scripts/a11y_import_start.py $PID '$SOURCE'" >/tmp/ricekit-import-hold-a11y.log 2>&1

for _ in $(seq 1 150); do
    if [ -f "$MARKER.release" ]; then
        exit 0
    fi
    sleep 0.2
done
exit 1
