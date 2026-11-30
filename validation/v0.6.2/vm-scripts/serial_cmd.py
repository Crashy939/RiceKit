#!/usr/bin/env python3
"""Run a command on the installed VM over the serial console."""
import pexpect, sys

command = sys.argv[1]
p = pexpect.spawn("python3", ["/home/Isaac/rk-vm/serial_session.py", command], timeout=600,
                  encoding="utf-8", codec_errors="replace")
p.expect(pexpect.EOF, timeout=600)
print(p.before.strip())
p.close()
