from vm import VM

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

v = VM()
try:
    v.boot_to_root()
    v.run("parted -s /dev/vda mklabel msdos mkpart primary ext4 1MiB 100% set 1 boot on", 120)
    v.run("mkfs.ext4 -F /dev/vda1", 120)
    v.run("mount /dev/vda1 /mnt", 30)

    ok = False
    for attempt in range(1, 4):
        print(f"[PACSTRAP attempt {attempt}]", flush=True)
        out = v.run("pacstrap -K /mnt base linux linux-firmware grub vim sudo networkmanager git python", 900)
        if "Failed to install packages" not in out and "error:" not in out.lower():
            ok = True
            break
    if not ok:
        raise RuntimeError("pacstrap failed after 3 attempts")

    v.run("genfstab -U /mnt >> /mnt/etc/fstab", 30)
    v.child.sendline("cat > /tmp/setup.sh <<'SCRIPT_EOF'")
    for line in SETUP.splitlines():
        v.child.sendline(line)
    v.child.sendline("SCRIPT_EOF")
    v.child.expect("__NOT_A_REAL_MARKER__", timeout=1) if False else None
    import time
    time.sleep(1)
    v.run("test -f /tmp/setup.sh && echo SCRIPT_OK", 30)
    v.run("cp /tmp/setup.sh /mnt/setup.sh && chmod +x /mnt/setup.sh", 30)
    out = v.run("arch-chroot /mnt /bin/bash /setup.sh", 900)
    print("[CHROOT]", "SETUP_COMPLETE" if "SETUP_COMPLETE" in out else out[-1500:], flush=True)
    if "SETUP_COMPLETE" not in out:
        raise RuntimeError("setup incomplete")
    v.run("umount -R /mnt", 60)
    v.child.sendline("reboot")
    print("[DONE] install complete; rebooting", flush=True)
except Exception as exc:
    print(f"[FAILED] {exc}", flush=True)
finally:
    v.close()
