#!/usr/bin/env bash
# Start one isolated integration GUI, confirm an apply through AT-SPI, and
# remain alive until its lock checkpoint is released by concurrency_harness.py.
set -eu

GUI_BIN="${RICEKIT_INTEGRATION_GUI:-/home/tester/ricekit-validation/bin/integration/ricekit}"
A11Y="${RICEKIT_A11Y_HELPER:-/home/tester/ricekit-validation/scripts/a11y_reacquire.py}"

marker=""
wait_file=""
if [ -n "${RICEKIT_TEST_FAULT:-}" ]; then
    marker="${RICEKIT_TEST_FAULT_FILE:?RICEKIT_TEST_FAULT_FILE is required}"
    extra_env="RICEKIT_TEST_FAULT=$RICEKIT_TEST_FAULT RICEKIT_TEST_FAULT_FILE=$marker RICEKIT_TEST_FAULT_TIMEOUT_SECS=${RICEKIT_TEST_FAULT_TIMEOUT_SECS:-180}"
    wait_file="$marker.done"
else
    marker="${RICEKIT_TEST_HOOK_FILE:?RICEKIT_TEST_HOOK_FILE is required}"
    extra_env="RICEKIT_TEST_HOOK=${RICEKIT_TEST_HOOK:?RICEKIT_TEST_HOOK is required} RICEKIT_TEST_HOOK_FILE=$marker"
    wait_file="$marker.release"
fi

for pid in $(pgrep -f '^/tmp/ricekit-integration-gui$' || true); do
    kill "$pid" 2>/dev/null || true
done
sleep 1
bash /home/tester/ricekit-validation/scripts/run_persistent_session.sh "$GUI_BIN" "$extra_env" library >/tmp/ricekit-hold-session.log 2>&1
dbus="${RICEKIT_SESSION_BUS:-unix:path=/run/user/1000/bus}"
a11y_exit=1
for _ in $(seq 1 20); do
    if su - tester -c "DBUS_SESSION_BUS_ADDRESS=$dbus AT_SPI_BUS_ADDRESS=${RICEKIT_AT_SPI_BUS:-unix:path=/run/user/1000/at-spi/bus} XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 timeout 120 python3 $A11Y $(basename "$GUI_BIN") apply_start comp-c" >/tmp/ricekit-hold-a11y.log 2>&1; then
        a11y_exit=0
        break
    fi
    sleep 0.5
done

if [ "$a11y_exit" -ne 0 ]; then
    exit 1
fi

for _ in $(seq 1 150); do
    if [ -f "$wait_file" ]; then
        exit 0
    fi
    sleep 0.2
done
exit 1
