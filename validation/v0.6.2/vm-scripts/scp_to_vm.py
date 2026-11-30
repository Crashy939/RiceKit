#!/usr/bin/env python3
"""Copy local files into the disposable VM via scp (password auth)."""
import pexpect, sys, os

local = sys.argv[1]
remote = sys.argv[2]
cmd = ["scp", "-r", "-P", "2222", "-o", "StrictHostKeyChecking=no",
       "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR",
       local, f"root@127.0.0.1:{remote}"]
p = pexpect.spawn(cmd[0], cmd[1:], timeout=int(os.environ.get("SCP_TIMEOUT", "300")),
                  encoding="utf-8", codec_errors="replace")
p.expect("password:", timeout=30)
p.sendline("test")
p.expect(pexpect.EOF, timeout=int(os.environ.get("SCP_TIMEOUT", "300")))
out = p.before.strip()
if out:
    print(out)
p.close()
