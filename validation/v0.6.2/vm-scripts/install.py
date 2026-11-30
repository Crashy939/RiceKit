import pexpect, sys, time, re

ISO = "/home/Isaac/Descargas/archlinux-2026.11.01-x86_64.iso"
ROOT = "/home/Isaac/rk-vm/arch/boot/x86_64"
DISK = "/home/Isaac/rk-vm/arch.qcow2"
LOG = "/home/Isaac/rk-vm/install.log"

cmd = [
    "qemu-system-x86_64", "-m", "2048", "-smp", "2",
    "-kernel", f"{ROOT}/vmlinuz-linux",
    "-initrd", f"{ROOT}/initramfs-linux.img",
    "-append", "console=ttyS0,115200 archisobasedir=arch archisolabel=ARCH_202611 copytoram",
    "-drive", f"file={DISK},if=virtio,format=qcow2",
    "-cdrom", ISO,
    "-nic", "user,model=virtio",
    "-nographic", "-monitor", "none",
]

log = open(LOG, "w", buffering=1)
child = pexpect.spawn(cmd[0], cmd[1:], timeout=600, encoding="utf-8", codec_errors="replace")
child.logfile_read = log

PROMPT = r"archiso[^\n]*[#$] "

def step(msg):
    print(f"[STEP] {msg}", flush=True)

def expect_prompt(timeout=600):
    child.expect(PROMPT, timeout=timeout)
    return child.before

def run(command, timeout=600, label=None):
    step(label or command[:90])
    child.sendline(command)
    out = expect_prompt(timeout)
    low = out.lower()
    if "error:" in low or "failed" in low or "command not found" in low:
        print("[WARN]", out[-900:], flush=True)
    return out

try:
    step("waiting for login prompt")
    child.expect(r"archiso login:", timeout=200)
    child.sendline("root")
    expect_prompt(60)
    step("root shell ready")

    run("ip link set dev enp0s7 up 2>/dev/null || true", 30)
    out = run("ping -c 2 -W 3 archlinux.org", 30, "check network")
    print("[NET]", "OK" if "2 received" in out or "bytes of data" in out else out[-300:], flush=True)

    run("parted -s /dev/vda mklabel msdos mkpart primary ext4 1MiB 100% set 1 boot on", 120)
    run("mkfs.ext4 -F /dev/vda1", 120)
    run("mount /dev/vda1 /mnt", 30)
    run("pacstrap -K /mnt base linux linux-firmware grub vim sudo networkmanager git python", 900, "pacstrap base system")
    run("genfstab -U /mnt >> /mnt/etc/fstab", 30)

    setup = r"""#!/bin/bash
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
pacman -Syu --noconfirm --needed hyprland gtk4 waybar rofi kitty hyprpaper cava xdg-utils xdotool >/tmp/pkg.log 2>&1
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
    step("writing setup script")
    child.sendline("cat > /tmp/setup.sh <<'SCRIPT_EOF'")
    for line in setup.splitlines():
        child.sendline(line)
    child.sendline("SCRIPT_EOF")
    expect_prompt(30)
    run("cp /tmp/setup.sh /mnt/setup.sh && chmod +x /mnt/setup.sh", 30)
    out = run("arch-chroot /mnt /bin/bash /setup.sh", 900, "arch-chroot package setup")
    if "SETUP_COMPLETE" not in out:
        print("[FATAL] setup did not complete:", out[-1500:], flush=True)
        raise RuntimeError("setup incomplete")

    run("umount -R /mnt", 60)
    step("rebooting into installed system")
    child.sendline("reboot")
    time.sleep(20)
    print("[DONE] installation phase complete", flush=True)
except Exception as exc:
    print(f"[FAILED] {exc}", flush=True)
    print("--- last serial output ---", flush=True)
    print(child.before[-2000:] if child.before else "", flush=True)
finally:
    child.close(force=True)
    log.close()
