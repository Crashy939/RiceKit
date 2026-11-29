ENVIRONMENT REPORT — v0.6.2 (ENV-001)

INSPECTION RESULTS (host not modified)

Virtualization: KVM device present (/dev/kvm, crw-rw-rw- root:kvm), 8 CPU
threads with vmx/svm flags.
Virtualization tools: qemu-system-x86_64, virt-install, virsh and xorriso are
installed; virt-viewer, genisoimage and cloud-localds are not.
Disk: 85 GB free on / (468 GB total, 81% used), shared with the host.
Memory: 7.0 GiB total, 501 MiB free, 2.8 GiB available; 4.2 GiB in use.
Existing VMs: debian13.qcow2 (21 GB) and win11.qcow2 (81 GB), both shut off;
neither is an Arch Linux desktop. No disposable Arch VM exists.
Network: HTTPS reachable (archlinux.org and geo.mirror.pkgbuild.com return
200); the earlier 403 was a HEAD request to the ISO file itself.
Graphical tools: Xvfb, xdotool, import, grim, hyprctl, waybar, rofi, kitty,
hyprpaper and cava are installed on the host.
Active session: Wayland (wayland-1) — this is the PRIMARY desktop and was not
used for any application or recovery test.
Arch ISO: none present locally.

BLOCKER:
No authorized disposable Arch Linux + Hyprland environment was available, and
it was not created during this phase.

REASON:
Creating it requires downloading an Arch ISO (~1.1 GB), performing an automated
Arch installation inside a new QEMU/KVM VM, installing the full Hyprland stack
and a dedicated test user, then running that VM while the primary desktop is
active. Only 2.8 GiB of RAM is available and 85 GB of shared disk space is
free; allocating 2-4 GiB to a second graphical session risks degrading the
primary desktop. No explicit authorization was granted for these privileged
setup steps, and the required report format forbids executing them without it.
Consequently ENV-001 acceptance criteria (functional disposable Hyprland
session, verified Wayland connection, reproducible setup, restore procedure)
are not met.

REQUIRED SOFTWARE:
Arch Linux live ISO, Hyprland (Lua config), GTK4, Waybar, Rofi, Kitty,
Hyprpaper, Cava, Pacman, systemd, a dedicated test user, and libvirt/QEMU with
snapshot support.

REQUIRED AUTHORIZATION:
Explicit approval to download the Arch ISO, create a new libvirt VM, allocate
approximately 20 GB of disk and 2-4 GiB of RAM, install packages inside that
VM, and attach an isolated network. No host package or configuration change is
proposed.

PROPOSED SETUP COMMANDS (NOT EXECUTED):
  curl -L -o ~/vm-images/archlinux-x86_64.iso \
    https://geo.mirror.pkgbuild.com/iso/latest/archlinux-x86_64.iso
  qemu-img create -f qcow2 ~/vm-images/ricekit-test.qcow2 20G
  virt-install --name ricekit-test --memory 3072 --vcpus 2 \
    --cdrom ~/vm-images/archlinux-x86_64.iso \
    --disk ~/vm-images/ricekit-test.qcow2 --os-variant archlinux \
    --network network=default --graphics spice
  # Inside the VM: archinstall with a dedicated test user, then
  # pacman -S hyprland gtk4 waybar rofi kitty hyprpaper cava
  virsh snapshot-create-as ricekit-test clean-baseline

ESTIMATED STORAGE REQUIREMENT:
Approximately 1.1 GB for the ISO plus 20 GB for the VM image; at least 25 GB
of the 85 GB free should remain reserved for snapshots.

TESTS BLOCKED:
ENV-001 acceptance, TEST-001 (Wayland scenarios 14, 27, 28), DESKTOP-001,
DESKTOP-002, DESKTOP-003, SEC-001 (real decoded-memory measurement), SEC-002
(ENOSPC and filesystem fault tests), SEC-003 (TLS fixtures), CAP-001
(Pacman and systemd capabilities), PERF-001 (real Wayland measurements),
GATE B and GATE D.

REQUIRED USER ACTION:
Approve the proposed disposable VM setup, or provide a pre-provisioned Arch
Hyprland VM with snapshot support and a dedicated test user.
