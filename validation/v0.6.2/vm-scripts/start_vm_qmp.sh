#!/usr/bin/env bash
set -u
DISK=/home/Isaac/rk-vm/arch.qcow2
SOCK=/home/Isaac/rk-vm/qmp.sock
PIDFILE=/home/Isaac/rk-vm/qemu.pid
pkill -f 'qemu-system-x86_64 -m 2048' 2>/dev/null || true
sleep 2
rm -f "$SOCK" /home/Isaac/rk-vm/serial.sock
nohup qemu-system-x86_64 \
  -m 2048 -smp 2 \
  -drive "file=$DISK,if=virtio,format=qcow2" \
  -nic user,model=virtio,hostfwd=tcp::2222-:22 \
  -vga none -device virtio-gpu-pci \
  -device virtio-keyboard-pci -device virtio-tablet-pci \
  -display vnc=:5 \
  -serial unix:/home/Isaac/rk-vm/serial.sock,server=on,wait=off \
  -qmp "unix:$SOCK,server=on,wait=off" \
  > /home/Isaac/rk-vm/boot-qmp.log 2>&1 &
echo $! > "$PIDFILE"
echo "qemu_pid=$(cat "$PIDFILE")"
