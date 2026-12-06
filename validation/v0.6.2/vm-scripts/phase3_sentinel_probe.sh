#!/bin/sh
set -u

out=/tmp/gatec-phase3-sentinel-probe.txt
: >"$out"
echo "probe_start=$(date -Is)" >>"$out"

(cd /tmp && python3 -m http.server 18080 --bind 127.0.0.1 >/tmp/gatec-phase3-http.log 2>&1) &
server=$!
for _ in $(seq 1 100); do
    if curl -sS --max-time 1 http://127.0.0.1:18080/ >/dev/null 2>&1; then break; fi
    sleep 0.01
done
printf sentinel >/tmp/phase3-fd-sentinel
exec 42</tmp/phase3-fd-sentinel
/home/tester/ricekit-validation/bin/ordinary/ricekit-preview-phase3 \
    --decode-stdin webp </tmp/gatec-preview-green.webp \
    >/tmp/gatec-phase3-sentinel.out 2>/tmp/gatec-phase3-sentinel.err &
helper=$!
loader=
for _ in $(seq 1 500); do
    loader=$(ps -eo pid=,args= | awk '/glycin-image-rs/{print $1; exit}')
    if [ -n "$loader" ]; then
        kill -STOP "$loader" 2>/dev/null || true
        break
    fi
    sleep 0.01
done

echo "helper=$helper loader=${loader:-none}" >>"$out"
if [ -n "$loader" ]; then
    echo "loader_cmd=$(tr '\0' ' ' </proc/$loader/cmdline)" >>"$out"
    echo "loader_ns=$(readlink /proc/$loader/ns/net) $(readlink /proc/$loader/ns/mnt) $(readlink /proc/$loader/ns/user)" >>"$out"
    echo "outer_endpoint=$(curl -sS --max-time 1 http://127.0.0.1:18080/ >/dev/null 2>&1; echo $?)" >>"$out"
    echo "loader_endpoint=$(nsenter -t "$loader" -n -- curl -sS --max-time 1 http://127.0.0.1:18080/ >/dev/null 2>&1; echo $?)" >>"$out"
    echo "loader_bus=$(nsenter -t "$loader" -m -- test -e /run/user/1000/bus; echo $?)" >>"$out"
    echo "loader_private=$(nsenter -t "$loader" -m -- test -e /home/tester/phase3-private-sentinel; echo $?)" >>"$out"
    echo "loader_fd42=$(for f in /proc/$loader/fd/*; do readlink "$f" 2>/dev/null; done | grep -F phase3-fd-sentinel >/dev/null; echo $?)" >>"$out"
    echo "loader_fds=$(for f in /proc/$loader/fd/*; do printf '%s=' "${f##*/}"; readlink "$f" 2>/dev/null; done | tr '\n' ' ')" >>"$out"
    kill -CONT "$loader" 2>/dev/null || true
else
    echo "capture=NOT_OBSERVED" >>"$out"
fi

helper_status=0
wait "$helper" 2>/dev/null || helper_status=$?
echo "helper_status=$helper_status" >>"$out"
kill "$server" 2>/dev/null || true
wait "$server" 2>/dev/null || true
cat "$out"
cat /tmp/gatec-phase3-sentinel.err >&2
