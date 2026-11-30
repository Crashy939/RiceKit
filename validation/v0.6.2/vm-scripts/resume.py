from vm import VM

v = VM()
try:
    v.boot_to_root()
    v.run("mount /dev/vda1 /mnt", 60)
    out = v.run("ls -l /mnt/setup.sh", 30)
    print("[SCRIPT]", "present" if "setup.sh" in out else out[-300:], flush=True)
    out = v.run("arch-chroot /mnt /bin/bash /setup.sh", 900)
    print("[CHROOT]", "SETUP_COMPLETE" if "SETUP_COMPLETE" in out else out[-2000:], flush=True)
    if "SETUP_COMPLETE" not in out:
        raise RuntimeError("setup incomplete")
    v.run("umount -R /mnt", 60)
    v.child.sendline("reboot")
    print("[DONE] install complete; rebooting", flush=True)
except Exception as exc:
    print(f"[FAILED] {exc}", flush=True)
finally:
    v.close()
