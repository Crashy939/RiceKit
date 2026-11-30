"""Boot the installed disposable VM from disk in the background."""

import subprocess, time, socket, os

DISK = "/home/Isaac/rk-vm/arch.qcow2"
LOG = "/home/Isaac/rk-vm/boot-installed.log"

cmd = ["qemu-system-x86_64", "-m", "2048", "-smp", "2",
       "-drive", f"file={DISK},if=virtio,format=qcow2",
       "-nic", "user,model=virtio,hostfwd=tcp::2222-:22",
       "-nographic", "-monitor", "none"]
log = open(LOG, "wb")
proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT)
with open("/home/Isaac/rk-vm/qemu.pid", "w") as f:
    f.write(str(proc.pid))
print(f"[BOOT] qemu pid={proc.pid}", flush=True)

for attempt in range(120):
    try:
        with socket.create_connection(("127.0.0.1", 2222), timeout=1):
            print("[BOOT] ssh port open", flush=True)
            break
    except OSError:
        time.sleep(1)
else:
    print("[FAILED] ssh port never opened", flush=True)
