import pexpect, base64, time

ISO = "/home/Isaac/Descargas/archlinux-2026.11.01-x86_64.iso"
ROOT = "/home/Isaac/rk-vm/arch/boot/x86_64"
DISK = "/home/Isaac/rk-vm/arch.qcow2"
LOG = "/home/Isaac/rk-vm/fix-grub.log"

qemu_cmd = ["qemu-system-x86_64", "-m", "2048", "-smp", "2",
            "-kernel", f"{ROOT}/vmlinuz-linux", "-initrd", f"{ROOT}/initramfs-linux.img",
            "-append", "console=ttyS0,115200 archisobasedir=arch archisolabel=ARCH_202611 copytoram",
            "-drive", f"file={DISK},if=virtio,format=qcow2", "-cdrom", ISO,
            "-nic", "user,model=virtio,hostfwd=tcp::2222-:22", "-nographic", "-monitor", "none"]
log = open(LOG, "w", buffering=1)
qemu = pexpect.spawn(qemu_cmd[0], qemu_cmd[1:], timeout=900, encoding="utf-8", codec_errors="replace")
qemu.logfile_read = log
PROMPT = r"archiso[^\n]*[#$] "

def serial(command, timeout=120):
    qemu.sendline(command)
    qemu.expect(PROMPT, timeout=timeout)
    return qemu.before

def ssh(command, timeout=300):
    cmd = ["ssh", "-p", "2222", "-o", "StrictHostKeyChecking=no",
           "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR",
           "root@127.0.0.1", command]
    p = pexpect.spawn(cmd[0], cmd[1:], timeout=timeout, encoding="utf-8", codec_errors="replace")
    p.expect("password:", timeout=30)
    p.sendline("test")
    p.expect(pexpect.EOF, timeout=timeout)
    out = p.before
    p.close()
    return out

try:
    qemu.expect("archiso login:", timeout=240)
    qemu.sendline("root")
    qemu.expect(PROMPT, timeout=60)
    serial("echo 'root:test' | chpasswd", 30)
    serial("sed -i 's/^#*PermitRootLogin.*/PermitRootLogin yes/' /etc/ssh/sshd_config", 30)
    serial("systemctl restart sshd", 60)
    time.sleep(2)
    print("[SSH]", "OK" if "SSH_OK" in ssh("echo SSH_OK") else "FAIL", flush=True)

    print(ssh("mount /dev/vda1 /mnt && echo MOUNTED")[-200:], flush=True)
    grub = """GRUB_DEFAULT=0
GRUB_TIMEOUT=5
GRUB_DISTRIBUTOR='Arch Linux'
GRUB_CMDLINE_LINUX_DEFAULT='console=ttyS0,115200'
GRUB_CMDLINE_LINUX=''
GRUB_TERMINAL=serial
GRUB_SERIAL_COMMAND='serial --speed=115200 --unit=0 --word=8 --parity=no --stop=1'
"""
    enc = base64.b64encode(grub.encode()).decode()
    print(ssh(f"echo {enc} | base64 -d > /mnt/etc/default/grub && cat /mnt/etc/default/grub")[-500:], flush=True)
    print(ssh("arch-chroot /mnt grub-mkconfig -o /boot/grub/grub.cfg", 300)[-300:], flush=True)
    print(ssh("arch-chroot /mnt systemctl enable sshd", 120)[-300:], flush=True)
    print(ssh("umount -R /mnt && echo UMOUNTED")[-200:], flush=True)
    qemu.sendline("reboot")
    print("[DONE] grub fixed", flush=True)
except Exception as exc:
    print(f"[FAILED] {exc}", flush=True)
finally:
    qemu.close(force=True)
    log.close()
