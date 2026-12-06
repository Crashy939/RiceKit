#!/usr/bin/env bash
# Start the integration GUI, execute graphical recovery, and hold at the
# recovery hook until the concurrency harness releases the lock.
set -eu

GUI_BIN="${RICEKIT_INTEGRATION_GUI:-/home/tester/ricekit-validation/bin/integration/ricekit}"
A11Y="${RICEKIT_A11Y_HELPER:-/home/tester/ricekit-validation/scripts/a11y_reacquire.py}"

marker="${RICEKIT_TEST_HOOK_FILE:?RICEKIT_TEST_HOOK_FILE is required}"
hook="${RICEKIT_TEST_HOOK:?RICEKIT_TEST_HOOK is required}"
for pid in $(pgrep -f '^/tmp/ricekit-integration-gui$' || true); do
    kill "$pid" 2>/dev/null || true
done
sleep 1
bash /home/tester/ricekit-validation/scripts/run_persistent_session.sh "$GUI_BIN" "RICEKIT_TEST_HOOK=$hook RICEKIT_TEST_HOOK_FILE=$marker" overview
dbus="${RICEKIT_SESSION_BUS:-unix:path=/run/user/1000/bus}"
result=1
for _ in $(seq 1 30); do
    if su - tester -c "DBUS_SESSION_BUS_ADDRESS=$dbus AT_SPI_BUS_ADDRESS=${RICEKIT_AT_SPI_BUS:-unix:path=/run/user/1000/at-spi/bus} XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 timeout 120 python3 $A11Y $(basename "$GUI_BIN") recover_start" >/tmp/ricekit-recover-a11y.log 2>&1; then
        result=0
        break
    fi
    sleep 0.5
done
if [ "$result" -ne 0 ]; then
    exit 1
fi
for _ in $(seq 1 150); do
    if [ -f "$marker.release" ]; then
        exit 0
    fi
    sleep 0.2
done
exit 1
