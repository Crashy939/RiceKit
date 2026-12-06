#!/bin/sh
set -u

out=/tmp/gatec-phase3-bwrap-controls.txt
: >"$out"
printf 'probe_start=%s\n' "$(date -Is)" >>"$out"
printf 'private-sentinel\n' >/home/tester/phase3-private-sentinel
printf 'fd-sentinel\n' >/tmp/phase3-fd-sentinel
(cd /tmp && python3 -m http.server 18080 --bind 127.0.0.1 >/tmp/gatec-phase3-http.log 2>&1) &
server=$!
for _ in $(seq 1 100); do
    if curl -sS --max-time 1 http://127.0.0.1:18080/ >/dev/null 2>&1; then break; fi
    sleep 0.01
done
exec 42</tmp/phase3-fd-sentinel
echo "outer_endpoint=$(curl -sS --max-time 1 http://127.0.0.1:18080/ >/dev/null 2>&1; echo $?)" >>"$out"

bwrap --unshare-all --die-with-parent --chdir / \
    --ro-bind /usr /usr --ro-bind /bin /bin --ro-bind /lib /lib --ro-bind /lib64 /lib64 \
    --ro-bind /etc /etc --dev /dev --proc /proc \
    --tmpfs /home --tmpfs /run --tmpfs /tmp --clearenv \
    /usr/bin/bash -c '
        echo "sandbox_endpoint=$(curl -sS --max-time 1 http://127.0.0.1:18080/ >/dev/null 2>&1; echo $?)"
        echo "sandbox_private=$(test -e /home/tester/phase3-private-sentinel; echo $?)"
        echo "sandbox_bus=$(test -e /run/user/1000/bus; echo $?)"
        echo "sandbox_fd42=$(test -e /proc/self/fd/42; echo $?)"
    ' >>"$out" 2>/tmp/gatec-phase3-bwrap-controls.err

echo "bwrap_status=$?" >>"$out"
kill "$server" 2>/dev/null || true
wait "$server" 2>/dev/null || true
cat "$out"
cat /tmp/gatec-phase3-bwrap-controls.err >&2
