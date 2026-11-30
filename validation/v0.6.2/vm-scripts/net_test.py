import pexpect, sys

ISO = "/home/Isaac/Descargas/archlinux-2026.11.01-x86_64.iso"
ROOT = "/home/Isaac/rk-vm/arch/boot/x86_64"
cmd = ["qemu-system-x86_64", "-m", "2048", "-smp", "2",
       "-kernel", f"{ROOT}/vmlinuz-linux", "-initrd", f"{ROOT}/initramfs-linux.img",
       "-append", "console=ttyS0,115200 archisobasedir=arch archisolabel=ARCH_202611 copytoram",
       "-drive", "file=/home/Isaac/rk-vm/arch.qcow2,if=virtio,format=qcow2",
       "-cdrom", ISO, "-nic", "user,model=virtio", "-nographic", "-monitor", "none"]
child = pexpect.spawn(cmd[0], cmd[1:], timeout=200, encoding="utf-8", codec_errors="replace")
child.logfile = sys.stdout
P = r"archiso[^\n]*[#$] "
try:
    child.expect(r"archiso login:", timeout=180)
    child.sendline("root")
    child.expect(P, timeout=30)
    for cmdline in [
        "curl -sS -o /dev/null -w 'geo=%{http_code} %{speed_download}B/s %{time_total}s\\n' --max-time 30 https://geo.mirror.pkgbuild.com/core/os/x86_64/core.db",
        "curl -sS -o /dev/null -w 'host=%{http_code} %{speed_download}B/s %{time_total}s\\n' --max-time 30 http://10.0.2.2:8899/core.db",
    ]:
        child.sendline(cmdline)
        child.expect(P, timeout=60)
        print("\n[RESULT]", child.before[-300:], flush=True)
finally:
    child.close(force=True)
