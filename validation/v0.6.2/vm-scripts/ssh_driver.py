"""Disposable Arch VM installer driven by serial login + non-interactive SSH."""

import pexpect, base64, time, sys

ISO = "/home/Isaac/Descargas/archlinux-2026.11.01-x86_64.iso"
ROOT = "/home/Isaac/rk-vm/arch/boot/x86_64"
DISK = "/home/Isaac/rk-vm/arch.qcow2"
LOG = "/home/Isaac/rk-vm/ssh-install.log"

SETUP = r"""#!/bin/bash
set -e
ln -sf /usr/share/zoneinfo/UTC /etc/localtime
sed -i 's/^#en_US.UTF-8/en_US.UTF-8/' /etc/locale.gen
locale-gen >/dev/null 2>&1 || true
echo 'LANG=en_US.UTF-8' > /etc/locale.conf
echo 'KEYMAP=us' > /etc/vconsole.conf
echo ricekit-test > /etc/hostname
echo '127.0.0.1 localhost' > /etc/hosts
echo 'root:test' | chpasswd
useradd -m -G wheel -s /bin/bash tester
echo 'tester:test' | chpasswd
sed -i 's/^# %wheel ALL=(ALL:ALL) ALL/%wheel ALL=(ALL:ALL) ALL/' /etc/sudoers
pacman -S --noconfirm --needed hyprland gtk4 waybar rofi kitty hyprpaper cava xdg-utils xdotool >/tmp/pkg.log 2>&1
grub-install /dev/vda
grub-mkconfig -o /boot/grub/grub.cfg >/dev/null
systemctl enable NetworkManager
mkdir -p /etc/systemd/system/getty@tty1.service.d
cat > /etc/systemd/system/getty@tty1.service.d/autologin.conf <<'AUTO'
[Service]
ExecStart=
ExecStart=-/sbin/agetty --autologin tester --noclear %I $TERM
AUTO
mkdir -p /home/tester/.config/hypr
cat > /home/tester/.config/hypr/hyprland.conf <<'HYPR'
monitor=,preferred,auto,1
exec-once=waybar
exec-once=hyprpaper
bind=SUPER,Q,exit,
HYPR
chown -R tester:tester /home/tester
cat > /home/tester/.bash_profile <<'PROFILE'
if [ -z "$DISPLAY" ] && [ -z "$WAYLAND_DISPLAY" ] && [ "$(tty)" = "/dev/tty1" ]; then
  exec Hyprland
fi
PROFILE
chown tester:tester /home/tester/.bash_profile
echo SETUP_COMPLETE
"""

log = open(LOG, "w", buffering=1)
qemu_cmd = ["qemu-system-x86_64", "-m", "2048", "-smp", "2",
            "-kernel", f"{ROOT}/vmlinuz-linux", "-initrd", f"{ROOT}/initramfs-linux.img",
            "-append", "console=ttyS0,115200 archisobasedir=arch archisolabel=ARCH_202611 copytoram",
            "-drive", f"file={DISK},if=virtio,format=qcow2",
            "-cdrom", ISO,
            "-nic", "user,model=virtio,hostfwd=tcp::2222-:22",
            "-nographic", "-monitor", "none"]
qemu = pexpect.spawn(qemu_cmd[0], qemu_cmd[1:], timeout=1200,
                     encoding="utf-8", codec_errors="replace")
qemu.logfile_read = log
PROMPT = r"archiso[^\n]*[#$] "

def serial(command, timeout=120):
    qemu.sendline(command)
    qemu.expect(PROMPT, timeout=timeout)
    return qemu.before

def ssh(command, timeout=900):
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
    print("[STEP] waiting for login", flush=True)
    qemu.expect("archiso login:", timeout=240)
    qemu.sendline("root")
    qemu.expect(PROMPT, timeout=60)
    print("[STEP] enabling sshd", flush=True)
    serial("echo 'root:test' | chpasswd", 30)
    serial("sed -i 's/^#*PermitRootLogin.*/PermitRootLogin yes/' /etc/ssh/sshd_config", 30)
    serial("systemctl restart sshd", 60)
    time.sleep(2)

    print("[STEP] ssh check", flush=True)
    out = ssh("echo SSH_OK && id -un")
    print("[SSH]", out.strip()[-200:], flush=True)
    if "SSH_OK" not in out:
        raise RuntimeError("ssh not working")

    print("[STEP] partitioning", flush=True)
    print(ssh("parted -s /dev/vda mklabel msdos mkpart primary ext4 1MiB 100% set 1 boot on && mkfs.ext4 -F /dev/vda1 && mount /dev/vda1 /mnt")[-500:], flush=True)

    ok = False
    for attempt in range(1, 4):
        print(f"[STEP] pacstrap attempt {attempt}", flush=True)
        out = ssh("pacstrap -K /mnt base linux linux-firmware grub vim sudo networkmanager git python", 900)
        print("[PACSTRAP]", out.strip()[-600:], flush=True)
        if "Failed to install packages" not in out and "error:" not in out.lower():
            ok = True
            break
    if not ok:
        raise RuntimeError("pacstrap failed")

    ssh("genfstab -U /mnt >> /mnt/etc/fstab", 60)
    encoded = base64.b64encode(SETUP.encode()).decode()
    ssh(f"echo {encoded} | base64 -d > /mnt/setup.sh && chmod +x /mnt/setup.sh", 60)
    print("[STEP] arch-chroot setup", flush=True)
    out = ssh("arch-chroot /mnt /bin/bash /setup.sh", 900)
    print("[CHROOT]", "SETUP_COMPLETE" if "SETUP_COMPLETE" in out else out[-2000:], flush=True)
    if "SETUP_COMPLETE" not in out:
        raise RuntimeError("setup incomplete")

    ssh("umount -R /mnt", 60)
    qemu.sendline("reboot")
    print("[DONE] installation complete", flush=True)
except Exception as exc:
    print(f"[FAILED] {exc}", flush=True)
finally:
    qemu.close(force=True)
    log.close()
