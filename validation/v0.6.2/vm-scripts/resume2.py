from vm import VM
import time

v = VM()
try:
    v.login("root")
    v.run("mount /dev/vda1 /mnt", 60)
    out = v.run("ls -l /mnt/setup.sh /mnt/etc/hostname", 30)
    print("[STATE]", out.strip()[-400:], flush=True)
    if "setup.sh" not in out:
        raise RuntimeError("setup script missing in installed system")
    out = v.run("arch-chroot /mnt /bin/bash /setup.sh", 900)
    print("[CHROOT]", "SETUP_COMPLETE" if "SETUP_COMPLETE" in out else out[-2000:], flush=True)
    if "SETUP_COMPLETE" not in out:
        raise RuntimeError("setup incomplete")
    v.run("umount -R /mnt", 60)
    v.child.sendline("reboot")
    time.sleep(5)
    print("[DONE] install complete; rebooting", flush=True)
except Exception as exc:
    print(f"[FAILED] {exc}", flush=True)
finally:
    v.close()
