"""Robust serial-console driver for the disposable Arch VM."""

import pexpect, time

ISO = "/home/Isaac/Descargas/archlinux-2026.11.01-x86_64.iso"
ROOT = "/home/Isaac/rk-vm/arch/boot/x86_64"
DISK = "/home/Isaac/rk-vm/arch.qcow2"
PROMPT = "__RICEKIT_VM_PROMPT__>"

class VM:
    def __init__(self, log="/home/Isaac/rk-vm/serial.log", boot_disk=True):
        cmd = ["qemu-system-x86_64", "-m", "2048", "-smp", "2",
               "-kernel", f"{ROOT}/vmlinuz-linux", "-initrd", f"{ROOT}/initramfs-linux.img",
               "-append", "console=ttyS0,115200 archisobasedir=arch archisolabel=ARCH_202611 copytoram",
               "-drive", f"file={DISK},if=virtio,format=qcow2",
               "-cdrom", ISO, "-nic", "user,model=virtio", "-nographic", "-monitor", "none"]
        self.log = open(log, "w", buffering=1)
        self.child = pexpect.spawn(cmd[0], cmd[1:], timeout=900,
                                   encoding="utf-8", codec_errors="replace")
        self.child.logfile_read = self.log
        self.boot_disk = boot_disk

    def login(self, user="root", password=None, timeout=240):
        self.child.expect("login:", timeout=timeout)
        self.child.sendline(user)
        if password:
            self.child.expect("Password:", timeout=30)
            self.child.sendline(password)
        # Wait for a real shell prompt (ANSI codes allowed between tokens).
        self.child.expect(r"root[^\n]*@archiso[^\n]*[#$]|ricekit-test[^\n]*[#$]", timeout=60)
        time.sleep(0.3)
        # Replace the prompt with a unique token that never appears in commands.
        self.child.sendline(f"export PS1='{PROMPT}'")
        # First match is the echo of the export line; second is the new prompt.
        self.child.expect(PROMPT, timeout=30)
        self.child.expect(PROMPT, timeout=30)

    def run(self, command, timeout=600, quiet=False):
        self.child.sendline(command)
        self.child.expect(PROMPT, timeout=timeout)
        out = self.child.before
        if not quiet:
            print(f"[$ {command[:100]}]", flush=True)
            low = out.lower()
            if "error:" in low or "cannot access" in low or "no such file" in low:
                print("[WARN]", out[-800:], flush=True)
        return out

    def close(self):
        self.child.close(force=True)
        self.log.close()
