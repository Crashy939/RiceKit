#!/bin/sh
set -u

out=/tmp/gatec-phase3-resource-probe.txt
: >"$out"
input=${1:-/tmp/gatec-phase3-noisy-1024.png}
printf 'input=%s\n' "$input" >>"$out"
printf 'probe_start=%s\n' "$(date -Is)" >>"$out"
for p in 578 64786 65090; do
    if [ -r "/proc/$p/smaps_rollup" ]; then
        pss=$(awk '/^Pss:/{print $2}' "/proc/$p/smaps_rollup")
        printf 'idle_gui_pss_kb pid=%s pss=%s\n' "$p" "$pss" >>"$out"
    fi
done
printf 'cache_root_mode=%s\n' "$(stat -c '%a %U:%G' /home/tester/.cache/ricekit/previews 2>/dev/null || echo missing)" >>"$out"
printf 'cache_bytes=%s\n' "$(du -sb /home/tester/.cache/ricekit/previews 2>/dev/null | awk '{print $1}' || echo 0)" >>"$out"

/home/tester/ricekit-validation/bin/ordinary/ricekit-preview-phase3 \
    --decode-stdin "${input##*.}" <"$input" \
    >/tmp/gatec-phase3-resource-a.out 2>/tmp/gatec-phase3-resource-a.err &
a=$!
/home/tester/ricekit-validation/bin/ordinary/ricekit-preview-phase3 \
    --decode-stdin "${input##*.}" <"$input" \
    >/tmp/gatec-phase3-resource-b.out 2>/tmp/gatec-phase3-resource-b.err &
b=$!

peak_a=0
peak_b=0
peak_tree=0
while kill -0 "$a" 2>/dev/null || kill -0 "$b" 2>/dev/null; do
    for root in "$a" "$b"; do
        [ -d "/proc/$root" ] || continue
        tree="$root $(pgrep -P "$root" 2>/dev/null || true)"
        sum=0
        for p in $tree; do
            value=$(awk '/^Pss:/{print $2}' "/proc/$p/smaps_rollup" 2>/dev/null || echo 0)
            sum=$((sum + value))
        done
        if [ "$root" = "$a" ] && [ "$sum" -gt "$peak_a" ]; then peak_a=$sum; fi
        if [ "$root" = "$b" ] && [ "$sum" -gt "$peak_b" ]; then peak_b=$sum; fi
    done
    total=$((peak_a + peak_b))
    if [ "$total" -gt "$peak_tree" ]; then peak_tree=$total; fi
    sleep 0.01
done

status_a=0
wait "$a" 2>/dev/null || status_a=$?
status_b=0
wait "$b" 2>/dev/null || status_b=$?
printf 'two_helper_pids=%s,%s\n' "$a" "$b" >>"$out"
printf 'two_helper_status=%s,%s\n' "$status_a" "$status_b" >>"$out"
printf 'peak_tree_pss_kb=%s\n' "$peak_tree" >>"$out"
printf 'peak_helper_a_tree_pss_kb=%s\n' "$peak_a" >>"$out"
printf 'peak_helper_b_tree_pss_kb=%s\n' "$peak_b" >>"$out"
printf 'output_a_bytes=%s\n' "$(stat -c '%s' /tmp/gatec-phase3-resource-a.out 2>/dev/null || echo 0)" >>"$out"
printf 'output_b_bytes=%s\n' "$(stat -c '%s' /tmp/gatec-phase3-resource-b.out 2>/dev/null || echo 0)" >>"$out"
cat "$out"
