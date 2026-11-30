ENVIRONMENT REPORT — v0.6.2 (ENV-001)

STATUS: ENV-001 COMPLETED after the user supplied the Arch ISO at
~/Descargas/archlinux-2026.11.01-x86_64.iso (1.3 GB, ISO 9660, bootable).

DISPOSABLE ENVIRONMENT

  Hypervisor:      QEMU/KVM (qemu-system-x86_64 11.1.3), user-mode networking
  Disk image:      /home/Isaac/rk-vm/arch.qcow2 (24 GiB qcow2, sparse)
  Host port:       SSH forwarded to guest 127.0.0.1:2222
  Serial console:  Unix socket /home/Isaac/rk-vm/serial.sock
  Install:         Arch Linux 2026.11.01, kernel 7.3.6-arch1-1
  Test user:       tester (password test, wheel and seat groups)
  Software:        Hyprland 0.57.2, GTK4 4.24.2, Waybar, Rofi, Kitty,
                   Hyprpaper, Cava, Pacman, systemd 262, seatd, openssh,
                   Xvfb, xdotool, ImageMagick, grim, ydotool
  Compositor:      Hyprland running with virtio-gpu DRM (/dev/dri/card0),
                   instance signature
                   11cbc6c577b84ffb1edf4df3fc5b6128c3ae6947_1796001419_670487036
                   and a virtual monitor "Virtual-1" 1280x800.
  Wayland proof:   grim screenshot of the real RiceKit GUI under Hyprland,
                   stored as screenshots/wayland-hyprland-gui.png.
  Isolation:       no host partition, package database, boot configuration or
                   primary desktop was modified. All writes are inside the
                   qcow2 image or under validation/v0.6.2/.

REPRODUCTION

Scripts are preserved in validation/v0.6.2/vm-scripts/. Order:
  1. make_fixtures.py         — create the three test rices (on host)
  2. install2.py              — pacstrap and configure the VM from the ISO
  3. fix_grub.py              — enable serial GRUB console and sshd
  4. vm_run.py                — boot the installed image in the background
  5. ssh_cmd.py / scp_to_vm.py — run commands and copy files into the VM

SETUP NOTES

- The first install attempt failed because the qcow2 image was placed on
  /tmp (tmpfs, 721 MB free) and ext4 aborted its journal. Recreating the
  image under /home with 84 GB free succeeded on the second pacstrap attempt.
- GRUB initially waited on a nonexistent graphical console; serial GRUB was
  configured and the system now boots unattended.
- openssh had to be installed inside the guest and root password login
  enabled before SSH automation worked.

RECOVERY PROCEDURE

The pristine state is the snapshot-free qcow2 plus the recorded original
file hashes below. To restore the test desktop, roll back with the engine or
delete/recreate the qcow2 image; the host is unaffected.

ORIGINAL STATE RECORDED

  /home/tester/.config/hypr/hyprland.conf
    sha256 5788cb7b1e9e08ac96a306b5d7f6bec7e8c7d569a38fb52010de95783f8f4b29
    mode 644 owner tester:tester
  Compositor defaults before application: gaps_in 5, gaps_out 20,
  border_size 1 (hyprctl getoption).
