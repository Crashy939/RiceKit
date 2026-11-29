# Privilege model

- `ricectl` refuses to run as root.
- No setuid binaries, privileged services or sudoers edits are created.
- No passwords are stored or read by RiceKit.
- Elevation is limited to one process:
  `/usr/bin/sudo /usr/bin/pacman -S --needed -- ...`.
- `sudo -E` is never used. Stdin, stdout and stderr are inherited.
- Executable paths are fixed and never taken from a manifest or catalog.
- Privileged installation requires the build-time `real-install` capability;
  editing `config.toml` alone is not sufficient.
- Even with the capability, explicit confirmation is required.
- Unattended rotation never invokes privileged operations.
